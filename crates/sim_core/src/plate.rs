//! A home-cooked portion keeps the facts of the pot it came from.
//!
//! A cooking chore that finishes stows its portions in the larder as one
//! [`Lot`] (`freshness.rs`). A [`Batch`] rides on that lot: who cooked it,
//! the event that recorded it, how the cooking went, and, when the dish was a
//! housemate's favourite rather than the cook's own, whose favourite it was.
//! A resident who takes a portion off the larder for a meal holds a [`Plate`]
//! naming the batch it came from. The larder's own rule decides which batch
//! that is (the oldest one still safe to eat), so Preview can say who made the
//! dish in front of them, and the diner's reaction follows the pot rather than
//! a guess. A lot with no batch (opening stock, a gift, a dish carried in) is
//! shown as untraced, never credited to whoever last cooked in the room.

use super::*;

/// Unattended minutes on a lit stove before a pot browns.
pub const BROWNS_AFTER: Minute = 5;
/// Unattended minutes on a lit stove before a pot burns on.
pub const SCORCHES_AFTER: Minute = 25;

pub const BERRY_RYE_RECIPE: &str = "cook-berry-rye-porridge";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BerryRyeRecipe {
    Tried,
    Known { origin: Id, teacher: Option<Id> },
}

/// How the pot came off the stove. Only time the pot sat unattended on the
/// stove changes it: a cook pulled away mid-cooking comes back to it later.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cooking {
    /// Cooked straight through with the cook at the stove.
    #[default]
    Even,
    /// Left a little while: browned, caught at the edges or the bottom.
    Browned,
    /// Left long enough to burn on.
    Scorched,
}

impl Cooking {
    pub fn from_unattended(minutes: Minute) -> Self {
        if minutes >= SCORCHES_AFTER {
            Self::Scorched
        } else if minutes >= BROWNS_AFTER {
            Self::Browned
        } else {
            Self::Even
        }
    }
}

/// The pot a lot of cooked portions came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    pub cook: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helper: Option<Id>,
    /// The cooking chore, for its recipe.
    pub chore: Id,
    /// The event that recorded the pot finished.
    pub cooked: u64,
    /// When the pot was put on.
    pub started: Minute,
    #[serde(default)]
    pub cooking: Cooking,
    /// Minutes the pot sat on the stove with the cook away.
    #[serde(default)]
    pub unattended: Minute,
    /// The housemate whose favourite this dish is, when it is not the cook's
    /// own favourite. Their liking adds weight to the cook's choice of pot
    /// (`decide/housework.rs`), so it is a real reason, not a guess.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorite_of: Option<Id>,
}

/// The portion a resident is eating, and where it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plate {
    pub item: Id,
    /// When its lot came into the larder; `None` for a portion already in
    /// the hands, whose lot was not kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<Minute>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch: Option<Batch>,
}

/// What Preview says about a plate, most telling line first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlateStory {
    pub headline: String,
    pub taste: String,
    pub making: Vec<String>,
    /// The choice someone made for a particular person, if there was one.
    pub care: Option<String>,
    /// The event that recorded the pot, for a link.
    pub cooked: Option<u64>,
}

fn clock(at: Minute) -> String {
    format!(
        "day {} at {:02}:{:02}",
        at / 1440 + 1,
        at % 1440 / 60,
        at % 60
    )
}

fn list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// How an ingredient tastes in the pot, in plain words.
fn flavour(data: &Content, item: Id) -> String {
    match data.items[item].key.as_str() {
        "smoked-fish" => "smoky fish".into(),
        "rye-flour" => "nutty rye".into(),
        "berry-preserve" => "sweet-sharp berry".into(),
        "dried-kelp" => "salty kelp".into(),
        "coarse-salt" => "salt".into(),
        _ => data.items[item].name.to_lowercase(),
    }
}

/// Whether the dish is baked on the stove plate rather than simmered in a pot.
fn baked(data: &Content, item: Id) -> bool {
    let key = &data.items[item].key;
    key.contains("bread") || key.contains("cake") || key.contains("bake")
}

/// The taste and smell of a portion: the recipe's own ingredients, then what
/// the stove did to them.
pub fn taste(data: &Content, item: Id, batch: &Batch) -> String {
    let flavours: Vec<String> = data.chores[batch.chore]
        .consumes
        .iter()
        .filter(|c| data.items[c.item_id].category != "supply")
        .map(|c| flavour(data, c.item_id))
        .collect();
    let first = flavours.first().cloned().unwrap_or_else(|| "it".into());
    let base = format!("Tastes of {}", list(&flavours));
    let stove = match (baked(data, item), batch.cooking) {
        (false, Cooking::Even) => format!("smooth, nothing caught, and it smells of {first}"),
        (false, Cooking::Browned) => {
            format!(
                "a little caught on the bottom of the pot, with a toasted edge to it, and it smells of {first}"
            )
        }
        (false, Cooking::Scorched) => format!(
            "burnt on at the bottom: a bitter, scorched taste runs through the {first}, and it smells of burnt pot"
        ),
        (true, Cooking::Even) => {
            format!("baked evenly, soft in the middle, and it smells of {first}")
        }
        (true, Cooking::Browned) => {
            format!("browned crisp at the edges, and it smells of {first}")
        }
        (true, Cooking::Scorched) => {
            "charred at the edges, bitter, and it smells of burnt crust".into()
        }
    };
    format!("{base}; {stove}.")
}

/// Everything Preview can truthfully say about one plate.
pub fn plate_story(data: &Content, eater: Id, plate: &Plate) -> PlateStory {
    let dish = &data.items[plate.item].name;
    let Some(batch) = plate.batch else {
        let why = if plate.made.is_some() {
            "came into the larder without a record of who cooked it"
        } else {
            "was already in hand, so which pot it came from was not kept"
        };
        return PlateStory {
            headline: format!("{dish} · not traced to a cook"),
            taste: format!("This portion {why}, so its taste is not told."),
            ..Default::default()
        };
    };
    let cook = &data.people[batch.cook].name;
    let chore = &data.chores[batch.chore];
    let verb = if chore.cold_prep {
        "prepared"
    } else if baked(data, plate.item) {
        "baked"
    } else {
        "cooked"
    };
    let headline = match batch.cooking {
        Cooking::Even => format!("{dish} {cook} {verb}"),
        Cooking::Browned => format!("{dish} {cook} {verb} · browned while {cook} was away"),
        Cooking::Scorched => format!("{dish} {cook} {verb} · scorched while {cook} was away"),
    };
    let mut making = vec![if chore.cold_prep {
        format!("{cook} prepared it at {}", clock(batch.started))
    } else {
        match batch.helper {
            Some(h) => format!(
                "{cook} {verb} it with {} helping, put on {}",
                data.people[h].name,
                clock(batch.started)
            ),
            None => format!("{cook} {verb} it, put on {}", clock(batch.started)),
        }
    }];
    if !chore.cold_prep {
        making.push(match batch.cooking {
            Cooking::Even => "It cooked straight through with the cook at the stove.".into(),
            _ => format!(
                "It sat on the stove {} minutes while {cook} was pulled away.",
                batch.unattended
            ),
        });
    }
    let used: Vec<String> = chore
        .consumes
        .iter()
        .map(|c| format!("{} {}", c.count, data.items[c.item_id].name.to_lowercase()))
        .collect();
    if !used.is_empty() {
        making.push(format!("Used {} from the household's stores.", list(&used)));
    }
    let care = batch.favorite_of.map(|j| {
        let them = &data.people[j].name;
        let own = data.people[batch.cook]
            .favorite_meal
            .as_deref()
            .and_then(|key| data.item_id(key))
            .map(|f| format!(" ({cook}'s own is {})", data.items[f].name.to_lowercase()))
            .unwrap_or_default();
        let lower = dish.to_lowercase();
        if j == eater {
            format!(
                "{dish} is {them}'s favourite, not {cook}'s{own}. {them}'s liking for it weighed in {cook}'s choice of what to cook."
            )
        } else {
            format!(
                "{cook} chose the {lower} with {them}'s liking for it in the balance{own}; {} is eating from the same pot.",
                data.people[eater].name
            )
        }
    });
    PlateStory {
        headline,
        taste: taste(data, plate.item, &batch),
        making,
        care,
        cooked: Some(batch.cooked),
    }
}

impl Sim {
    /// The housemate whose favourite this cooking chore makes, when it is not
    /// the cook's own favourite. The lowest id wins a tie, so it is stable.
    pub(crate) fn favorite_cooked_for(&self, i: Id, chore: &Chore) -> Option<Id> {
        let makes = |dish: Id| chore.produces.iter().any(|p| p.item_id == dish);
        if self.favorite_meal(i).is_some_and(makes) {
            return None;
        }
        self.household(self.s.data.people[i].home)
            .into_iter()
            .filter(|&j| j != i)
            .find(|&j| self.favorite_meal(j).is_some_and(makes))
    }

    /// The lot the next portion of this dish leaves the larder from: the
    /// oldest one still safe to eat, as `sync_lots` takes it.
    pub(crate) fn next_lot(&self, larder: Id, item: Id) -> Option<Lot> {
        let life = self.shelf_life(item)?;
        let now = self.s.clock.now;
        self.s
            .larder_lots
            .get(&larder)?
            .iter()
            .filter(|l| l.item == item && l.age_at(now) < life)
            .min_by_key(|l| l.made)
            .copied()
    }

    /// Whether the next portion of this dish is from a pot that burnt on.
    pub(crate) fn next_portion_scorched(&self, larder: Id, item: Id) -> bool {
        self.next_lot(larder, item)
            .and_then(|l| l.batch)
            .is_some_and(|b| b.cooking == Cooking::Scorched)
    }

    /// A finished pot: mark the lot its portions went into with where they
    /// came from. Run after the pot's done event is logged, at the same
    /// minute the portions were stowed.
    pub(crate) fn mark_batch(&mut self, home: Id, items: &[Id], batch: Batch) {
        let Some(l) = self.larder(home) else { return };
        let now = self.s.clock.now;
        let Some(lots) = self.s.larder_lots.get_mut(&l) else {
            return;
        };
        for &item in items {
            if let Some(lot) = lots
                .iter_mut()
                .rev()
                .find(|lot| lot.item == item && lot.made == now && lot.batch.is_none())
            {
                lot.batch = Some(batch);
            }
        }
    }

    /// How a finished cooking task came off the stove.
    pub(crate) fn cooking_result(task: &Task, now: Minute) -> (Cooking, Minute) {
        let unattended = now.saturating_sub(task.started).saturating_sub(task.done);
        (Cooking::from_unattended(unattended), unattended)
    }

    /// The diner has finished the plate: a burnt pot sours the meal, and a
    /// favourite cooked by someone else warms them to the cook. Returns
    /// whether the meal still counts toward learning to like the dish.
    pub(crate) fn taste_plate(&mut self, i: Id, plate: Option<Plate>) -> bool {
        let Some(plate) = plate else { return true };
        let Some(batch) = plate.batch else {
            return true;
        };
        let scorched = batch.cooking == Cooking::Scorched;
        let favour = batch.favorite_of == Some(i) && batch.cook != i;
        if !scorched && !favour {
            return true;
        }
        let who = self.s.data.people[i].name.clone();
        let cook = self.s.data.people[batch.cook].name.clone();
        let dish = self.s.data.items[plate.item].name.to_lowercase();
        let made = if baked(&self.s.data, plate.item) {
            "baked"
        } else {
            "cooked"
        };
        let mut note = if batch.cook == i {
            format!("{who} ate the {dish} they {made} themself")
        } else {
            format!("{who} ate the {dish} {cook} {made}")
        };
        if favour {
            note.push_str(&format!(", {who}'s favourite"));
            let a = self.edit(i);
            a.emotion = (a.emotion + 25).clamp(-1000, 1000);
            if let Some(b) = a.bonds.get_mut(&batch.cook) {
                b.trust = (b.trust + 2).min(40);
            }
        }
        if scorched {
            note.push_str(&format!(
                "; it had burnt on while it sat {} minutes on the stove and tasted bitter",
                batch.unattended
            ));
            let a = self.edit(i);
            a.emotion = (a.emotion - 20).clamp(-1000, 1000);
        }
        let kind = if scorched {
            "scorched meal"
        } else {
            "favourite cooked"
        };
        let id = self.log(
            i,
            "items",
            kind,
            (batch.cook != i).then_some(batch.cook),
            note.clone(),
            Payload::Item {
                item: plate.item,
                container: None,
                quantity: 1,
                used: true,
            },
            vec![batch.cooked],
        );
        self.remember(i, id, note);
        !scorched
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A home with a larder, a cooking pot and two housemates.
    fn kitchen() -> (Sim, Id, Id, Id) {
        let mut sim = Sim::new(42, VILLAGE);
        let (cook, home) = (0..sim.s.data.people.len())
            .filter(|&i| sim.s.data.people[i].machine.is_none())
            .map(|i| (i, sim.s.data.people[i].home))
            .find(|&(i, home)| {
                sim.larder(home).is_some()
                    && sim.household(home).len() >= 2
                    && sim.find_equipment(i, "cook").is_some()
            })
            .expect("a household that can cook");
        let other = sim
            .household(home)
            .into_iter()
            .find(|&j| j != cook)
            .unwrap();
        // An empty larder, so every pot fits and no older lot gets in the way.
        let l = sim.larder(home).unwrap();
        for slot in &mut sim.s.container_inventory[l] {
            slot.count = 0;
        }
        sim.s.larder_lots.remove(&l);
        // No favourites to begin with; a test that needs one sets it.
        for j in sim.household(home) {
            sim.s.data.people[j].favorite_meal = None;
            sim.edit(j).learned_favorite = None;
        }
        sim.s.clock.now = 1440 + 16 * 60;
        (sim, cook, other, home)
    }

    fn cook_pot(sim: &mut Sim, i: Id, key: &str, away: Minute) -> Id {
        let k = sim.s.data.chores.iter().position(|c| c.key == key).unwrap();
        // The ingredients were taken when the pot went on (`begin_chore`);
        // this starts from the pot already on the stove.
        let home = sim.s.data.people[i].home;
        let now = sim.s.clock.now;
        let minutes = sim.s.data.chores[k].minutes;
        let for_whom = sim.favorite_cooked_for(i, &sim.s.data.chores[k].clone());
        sim.edit(i).room = home;
        sim.edit(i).task = Some(Task {
            chore: k,
            room: home,
            done: 0,
            started: now,
            tools: vec![],
            with: None,
            broken: u8::from(away > 0),
            cause: 0,
            for_whom,
        });
        sim.s.clock.now += minutes + away;
        sim.edit(i).task.as_mut().unwrap().done = minutes;
        sim.complete_chore(i, k);
        sim.s.data.chores[k].produces[0].item_id
    }

    #[test]
    fn berry_rye_lesson_changes_the_next_stocked_cooking_choice() {
        let (mut sim, cook, learner, home) = kitchen();
        let recipe = sim
            .s
            .data
            .chores
            .iter()
            .position(|c| c.key == BERRY_RYE_RECIPE)
            .unwrap();
        let fish = sim
            .s
            .data
            .chores
            .iter()
            .position(|c| c.key == "cook-fish-porridge")
            .unwrap();
        let dish = sim.s.data.chores[recipe].produces[0].item_id;
        let berry = sim.s.data.item_id("berry-preserve").unwrap();

        let cook_batch = |sim: &mut Sim, resident, chore| {
            sim.begin_chore(
                resident,
                Plan {
                    act: Personal,
                    to: home,
                    peer: None,
                    score: 0,
                    packed: None,
                    visit: None,
                    errand: None,
                    chore: Some(chore),
                    why: None,
                },
            );
            let task = sim.get(resident).task.as_ref().expect("batch on the stove");
            let helper = task.with;
            let minutes = sim.get(resident).end - sim.s.clock.now;
            sim.s.clock.now += minutes;
            sim.edit(resident).chore_run = None;
            sim.progress_chore(resident, chore, minutes);
            helper
        };
        // Prior experience comes from making a real batch of fish porridge.
        crate::tests::relocate(&mut sim, cook, home);
        crate::tests::relocate(&mut sim, learner, home);
        for key in ["smoked-fish", "rye-flour", "stove-wood", "berry-preserve"] {
            let item = sim.s.data.item_id(key).unwrap();
            assert_eq!(sim.stow_stores(home, item, 4), 0);
        }
        for j in sim.household(home) {
            sim.edit(j).act = Sleep;
        }
        assert_ne!(sim.berry_rye_preference(cook), Some(75));
        cook_batch(&mut sim, cook, fish);
        let fish_dish = sim.s.data.chores[fish].produces[0].item_id;
        let leftovers = sim.stores_of(home, fish_dish);
        assert!(sim.use_stores(home, fish_dish, leftovers));

        sim.s.clock.now = (5 * 1440 + 17 * 60..5 * 1440 + 18 * 60)
            .find(|&minute| draw(sim.s.seed, cook, minute) % 5 != 0)
            .unwrap();
        let before = sim.stores_of(home, berry);
        assert_eq!(sim.berry_rye_preference(cook), Some(75));
        cook_batch(&mut sim, cook, recipe);
        assert_eq!(sim.stores_of(home, berry), before - 1);
        assert!(sim.stores_of(home, dish) > 0);
        assert_eq!(
            sim.get(cook).berry_rye_recipe,
            Some(BerryRyeRecipe::Known {
                origin: cook,
                teacher: None
            })
        );
        assert_eq!(sim.get(learner).berry_rye_recipe, None);
        let leftovers = sim.stores_of(home, dish);
        assert!(sim.use_stores(home, dish, leftovers));

        sim.s.clock.now = (6 * 1440 + 17 * 60..6 * 1440 + 18 * 60)
            .find(|&minute| {
                draw(sim.s.seed, learner, minute) % 100
                    < 45 + sim.s.data.people[learner].community as u64 / 2
            })
            .unwrap();
        let now = sim.s.clock.now;
        let helper = sim.edit(learner);
        helper.act = Rest;
        helper.start = now - 15;
        helper.end = now + 60;
        helper.last_chat = 0;
        helper.hunger = 100;
        assert_eq!(cook_batch(&mut sim, cook, recipe), Some(learner));
        assert_eq!(
            sim.get(learner).berry_rye_recipe,
            Some(BerryRyeRecipe::Known {
                origin: cook,
                teacher: Some(cook)
            })
        );

        sim.s.clock.now = 6 * 1440 + 19 * 60;
        let leftovers = sim.stores_of(home, dish);
        assert!(sim.use_stores(home, dish, leftovers));
        let actor = sim.edit(learner);
        actor.act = Rest;
        actor.hunger = 150;
        actor.fatigue = 0;
        let meal_choice = |sim: &Sim| {
            sim.chore_offers(learner)
                .into_iter()
                .find(|offer| sim.s.data.chores[offer.chore].kind == "cook")
                .map(|offer| offer.chore)
        };
        assert_eq!(meal_choice(&sim), Some(recipe));
        let reserve = sim.stores_of(home, berry);
        assert!(sim.use_stores(home, berry, reserve));
        assert!(meal_choice(&sim).is_some_and(|choice| choice != recipe));
        assert_eq!(sim.stow_stores(home, berry, reserve), 0);
        cook_batch(&mut sim, learner, recipe);
        assert_eq!(sim.stores_of(home, berry), reserve - 1);
        assert!(sim.stores_of(home, dish) > 0);
    }

    #[test]
    fn time_away_from_the_stove_scorches_the_pot_and_the_portion_carries_it() {
        let (mut sim, cook, diner, home) = kitchen();
        let l = sim.larder(home).unwrap();
        // Straight through: an even pot, traced to its cook and event.
        let dish = cook_pot(&mut sim, cook, "cook-fish-porridge", 0);
        let even = sim.next_lot(l, dish).and_then(|lot| lot.batch).unwrap();
        assert_eq!((even.cook, even.cooking), (cook, Cooking::Even));
        let done = sim.s.event(even.cooked).expect("the pot's event");
        assert_eq!((done.actor, done.kind.as_str()), (cook, "done"));
        let words = taste(&sim.s.data, dish, &even);
        assert!(
            words.contains("smoky fish") && words.contains("nutty rye"),
            "{words}"
        );
        assert!(!words.contains("burnt"), "{words}");

        let browned_dish = cook_pot(&mut sim, cook, "cook-kelp-pottage", BROWNS_AFTER);
        let browned = sim
            .next_lot(l, browned_dish)
            .and_then(|lot| lot.batch)
            .unwrap();
        assert_eq!(browned.cooking, Cooking::Browned);
        let words = taste(&sim.s.data, browned_dish, &browned);
        assert!(
            words.contains("toasted edge") && words.contains("smells of salty kelp"),
            "{words}"
        );

        // The same recipe left forty minutes: burnt on, and it says so.
        let tray = cook_pot(&mut sim, cook, "cook-berry-flatbread", 40);
        let burnt = sim.next_lot(l, tray).and_then(|lot| lot.batch).unwrap();
        assert_eq!((burnt.cooking, burnt.unattended), (Cooking::Scorched, 40));
        let words = taste(&sim.s.data, tray, &burnt);
        assert!(
            words.contains("sweet-sharp berry") && words.contains("charred"),
            "{words}"
        );
        assert_eq!(
            Cooking::from_unattended(BROWNS_AFTER),
            Cooking::Browned,
            "a short wait only browns it"
        );

        // A diner takes the next portion of each and holds the right pot.
        sim.edit(diner).room = home;
        sim.edit(diner).hunger = 400;
        let mood = sim.get(diner).emotion;
        let lot = sim.next_lot(l, tray).unwrap();
        assert!(sim.take_item_from_container(diner, tray, l));
        let plate = Plate {
            item: tray,
            made: Some(lot.made),
            batch: lot.batch,
        };
        assert_eq!(plate.batch, Some(burnt));
        // The burnt plate sours the meal and is recorded against the pot.
        assert!(!sim.taste_plate(diner, Some(plate)));
        assert!(sim.get(diner).emotion < mood);
        let reaction = sim.s.events.back().unwrap();
        assert_eq!(reaction.kind, "scorched meal");
        assert!(reaction.parents.contains(&burnt.cooked));
        // An even plate passes without a word.
        let even_plate = Plate {
            item: dish,
            made: None,
            batch: Some(even),
        };
        assert!(sim.taste_plate(diner, Some(even_plate)));

        // With both in the larder, the next diner passes over the burnt tray.
        let pick = sim.larder_meal_for(diner, home);
        assert_eq!(pick, Some(dish), "the unburnt porridge is chosen");

        // Save and resume: the lots keep their cook, event and result.
        let saved = serde_json::to_string(&sim.s.larder_lots).unwrap();
        let back: BTreeMap<Id, Vec<Lot>> = serde_json::from_str(&saved).unwrap();
        assert_eq!(back, sim.s.larder_lots);
        let plate_json = serde_json::to_string(&plate).unwrap();
        assert_eq!(serde_json::from_str::<Plate>(&plate_json).unwrap(), plate);
        // An older save's lot, without a batch, reads back untraced.
        let old: Lot = serde_json::from_str(r#"{"item":3,"made":10,"count":2}"#).unwrap();
        assert_eq!(old.batch, None);
        let story = plate_story(
            &sim.s.data,
            diner,
            &Plate {
                item: dish,
                made: Some(10),
                batch: None,
            },
        );
        assert!(story.headline.contains("not traced"), "{}", story.headline);
        assert_eq!(story.care, None);
    }

    #[test]
    fn a_housemates_favourite_cooked_by_someone_else_is_told_and_felt() {
        let (mut sim, cook, diner, _) = kitchen();
        let flat = sim.s.data.item_id("berry-flatbread").unwrap();
        sim.s.data.people[cook].favorite_meal = Some("fish-porridge".into());
        sim.s.data.people[diner].favorite_meal = Some("berry-flatbread".into());
        let k = sim
            .s
            .data
            .chores
            .iter()
            .position(|c| c.key == "cook-berry-flatbread")
            .unwrap();
        let chore = sim.s.data.chores[k].clone();
        assert_eq!(sim.favorite_cooked_for(cook, &chore), Some(diner));
        // Control: the cook's own favourite is cooked for no one else.
        let pk = sim
            .s
            .data
            .chores
            .iter()
            .position(|c| c.key == "cook-fish-porridge")
            .unwrap();
        assert_eq!(
            sim.favorite_cooked_for(cook, &sim.s.data.chores[pk].clone()),
            None
        );
        let item = cook_pot(&mut sim, cook, "cook-berry-flatbread", 0);
        assert_eq!(item, flat);
        let l = sim.larder(sim.s.data.people[cook].home).unwrap();
        let batch = sim.next_lot(l, flat).and_then(|lot| lot.batch).unwrap();
        assert_eq!(batch.favorite_of, Some(diner));
        let plate = Plate {
            item: flat,
            made: None,
            batch: Some(batch),
        };
        let story = plate_story(&sim.s.data, diner, &plate);
        let care = story.care.expect("the choice is told");
        let fish = sim.s.data.item_id("fish-porridge").unwrap();
        assert!(
            care.contains("favourite") && care.contains(&sim.s.data.items[fish].name),
            "{care}"
        );
        let trust = |sim: &Sim| sim.get(diner).bonds.get(&cook).map(|b| b.trust);
        let before = trust(&sim);
        assert!(sim.taste_plate(diner, Some(plate)));
        assert_eq!(sim.s.events.back().unwrap().kind, "favourite cooked");
        if let (Some(a), Some(b)) = (before, trust(&sim)) {
            assert!(b >= a);
        }
        // The cook eating their own pot is not a favour to themself.
        let own = Plate {
            item: flat,
            made: None,
            batch: Some(Batch {
                favorite_of: Some(cook),
                ..batch
            }),
        };
        let events = sim.s.stats.events;
        assert!(sim.taste_plate(cook, Some(own)));
        assert_eq!(sim.s.stats.events, events);
    }

    #[test]
    fn browned_bake_mentions_its_real_ingredient_aroma() {
        let sim = Sim::new(42, VILLAGE);
        let dish = sim.s.data.item_id("berry-flatbread").unwrap();
        let chore = sim
            .s
            .data
            .chores
            .iter()
            .position(|chore| chore.key == "cook-berry-flatbread")
            .unwrap();
        let batch = Batch {
            cook: 0,
            helper: None,
            chore,
            cooked: 0,
            started: 0,
            cooking: Cooking::Browned,
            unattended: BROWNS_AFTER,
            favorite_of: None,
        };

        let words = taste(&sim.s.data, dish, &batch);
        assert!(
            words.contains("browned crisp") && words.contains("smells of sweet-sharp berry"),
            "{words}"
        );
    }
}
