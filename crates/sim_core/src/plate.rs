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

pub const BERRY_RYE_RECIPE: &str = "cook-berry-kissel";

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
    fn from_unattended(minutes: Minute) -> Self {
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
        "potato-flour" => "potato".into(),
        "berry-preserve" => "sweet-sharp berry".into(),
        "dried-kelp" => "salty kelp".into(),
        "rice" => "rice".into(),
        "luncheon-meat" => "salty luncheon meat".into(),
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
