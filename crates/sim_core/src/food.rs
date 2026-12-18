//! The food ledger: every serving on a counter is accounted for from the
//! moment it arrives to the moment it leaves.
//!
//! A counter's servings (`State::stock`) only move through this module. They
//! come in as staples provisioned at dawn or as a catch landed by a crew, and
//! go out seated (served), carried away (packed) or thrown out (spoiled).
//! Nothing resets: what was not eaten yesterday is still on the counter
//! today, a day older, and a fresh kitchen throws out what it has held for
//! two dawns. The books must balance for every counter at every moment:
//!
//! `opening + provisioned + landed == on hand + served + packed + spoiled`
//!
//! `Sim::food_audit` checks exactly that, and `Sim::food_totals` gives the
//! island-wide figures for the doctor and the chronicle.

use super::*;

/// Servings one landed kilogram of catch makes at a counter.
pub const SERVINGS_PER_KG: usize = 1;

/// The running books of one counter. All figures are servings since the
/// record began, except `aged`, which is how many of the servings on hand
/// have already seen one dawn.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodAccount {
    pub opening: usize,
    pub provisioned: usize,
    pub landed: usize,
    pub served: usize,
    pub packed: usize,
    pub spoiled: usize,
    pub aged: usize,
    /// Bodies turned away from the empty counter, and the times it ran out.
    pub turned_away: usize,
    pub ran_out: usize,
    /// Servings drawn (served or packed) since the last dawn: what the cook
    /// goes by when deciding how much to put out tomorrow.
    #[serde(default)]
    pub drawn_today: usize,
}

impl FoodAccount {
    pub fn inflow(&self) -> usize {
        self.opening + self.provisioned + self.landed
    }
    pub fn outflow(&self) -> usize {
        self.served + self.packed + self.spoiled
    }
}

/// What happened to servings at a counter, as told in an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FoodFlow {
    /// Old servings thrown out at dawn.
    Spoiled,
    /// The last serving left the counter.
    RanOut,
    /// A hungry body found the counter empty.
    WentWithout,
}

impl State {
    /// Bring the books in line with the counters as they stand: a new world,
    /// an old save without books, or a scenario whose stock was edited while
    /// detached all open their account at what is on the counter now.
    pub(super) fn rebase_food(&mut self) {
        self.food.resize(self.stock.len(), FoodAccount::default());
        for (account, &on_hand) in self.food.iter_mut().zip(&self.stock) {
            if account.inflow() != on_hand + account.outflow() {
                *account = FoodAccount {
                    opening: on_hand,
                    ..FoodAccount::default()
                };
            }
            account.aged = account.aged.min(on_hand);
        }
    }
}

impl Sim {
    /// A fresh kitchen (a settlement's main counter) cooks from what came in
    /// and cannot keep it; a reserve counter holds shelf-stable pantry fare.
    fn perishable(&self, k: Id) -> bool {
        self.s.data.index.towns.iter().any(|town| town.primary == k)
    }
    fn account(&mut self, k: Id) -> &mut FoodAccount {
        if self.s.food.len() != self.s.stock.len() {
            self.s.rebase_food();
        }
        &mut self.s.food[k]
    }
    /// A crew lands `kg` of catch on counter `k`.
    pub(super) fn land_food(&mut self, k: Id, kg: usize) {
        let servings = kg * SERVINGS_PER_KG;
        self.account(k).landed += servings;
        self.s.stock[k] += servings;
    }
    /// One serving leaves counter `k` for resident `i`: seated, or packed to
    /// carry. The oldest serving goes first. False if the counter is empty.
    pub(super) fn draw_food(&mut self, i: Id, k: Id, packed: bool) -> bool {
        if self.s.stock[k] == 0 {
            return false;
        }
        self.s.stock[k] -= 1;
        let account = self.account(k);
        account.aged = account.aged.saturating_sub(1);
        account.drawn_today += 1;
        if packed {
            account.packed += 1;
        } else {
            account.served += 1;
        }
        if self.s.stock[k] == 0 {
            let account = self.account(k);
            account.ran_out += 1;
            let a = *account;
            let name = self.s.data.objects[k].key.clone();
            self.log(
                i,
                "food",
                "ran_out",
                None,
                format!(
                    "{name}: the last serving went; since the record began {} provisioned, {} landed, {} served, {} packed, {} spoiled",
                    a.provisioned, a.landed, a.served, a.packed, a.spoiled
                ),
                Payload::Food {
                    counter: k,
                    flow: FoodFlow::RanOut,
                    servings: a.drawn_today,
                    left: 0,
                },
                vec![],
            );
        }
        true
    }
    /// Resident `i` came to counter `k` hungry and found nothing on it.
    pub(super) fn went_without(&mut self, i: Id, k: Id) {
        self.account(k).turned_away += 1;
        let name = self.s.data.objects[k].key.clone();
        let hunger = self.get(i).hunger;
        self.log(
            i,
            "food",
            "went_without",
            None,
            format!("{name}: nothing left to serve, hunger {hunger}"),
            Payload::Food {
                counter: k,
                flow: FoodFlow::WentWithout,
                servings: 0,
                left: 0,
            },
            vec![],
        );
    }
    /// Dawn at the counters. Nothing is reset: a fresh kitchen throws out what
    /// has sat through two dawns, what is left grows a day older, and the
    /// day's staples are put out on top of it. A reserve shelf keeps, and is
    /// only topped back up to its mark.
    pub(super) fn food_dawn(&mut self) {
        let n = self.agents.len();
        for k in 0..self.s.stock.len() {
            let mark = self.s.data.objects[k].supply * n;
            if self.perishable(k) {
                let spoiled = self.account(k).aged.min(self.s.stock[k]);
                self.s.stock[k] -= spoiled;
                let left = self.s.stock[k];
                let account = self.account(k);
                account.spoiled += spoiled;
                account.aged = left;
                // The cook cooks for the day they expect: yesterday's custom
                // and a quarter over, never less than a quarter of the mark
                // nor more than the mark, less what is kept from yesterday.
                // A day busier than the last one can empty the counter.
                let expected = (account.drawn_today * 5 / 4 + 2).clamp(mark / 4, mark);
                let cooked = expected.saturating_sub(left);
                account.drawn_today = 0;
                account.provisioned += cooked;
                self.s.stock[k] += cooked;
                if spoiled > 0 {
                    // Told by whoever is in the room, or the first resident.
                    let room = self.s.data.objects[k].room;
                    let teller = self.present[room].iter().next().copied().unwrap_or(0);
                    let name = self.s.data.objects[k].key.clone();
                    self.log(
                        teller,
                        "food",
                        "spoiled",
                        None,
                        format!("{name}: {spoiled} servings two dawns old thrown out, {left} kept from yesterday"),
                        Payload::Food {
                            counter: k,
                            flow: FoodFlow::Spoiled,
                            servings: spoiled,
                            left,
                        },
                        vec![],
                    );
                }
            } else {
                let top_up = mark.saturating_sub(self.s.stock[k]);
                self.account(k).drawn_today = 0;
                self.account(k).provisioned += top_up;
                self.s.stock[k] += top_up;
            }
        }
    }
    /// The books of every counter, in service order.
    pub fn food_accounts(&self) -> &[FoodAccount] {
        &self.s.food
    }
    /// Island-wide totals: one account summed over every counter, and the
    /// servings on hand.
    pub fn food_totals(&self) -> (FoodAccount, usize) {
        let mut sum = FoodAccount::default();
        for a in &self.s.food {
            sum.opening += a.opening;
            sum.provisioned += a.provisioned;
            sum.landed += a.landed;
            sum.served += a.served;
            sum.packed += a.packed;
            sum.spoiled += a.spoiled;
            sum.aged += a.aged;
            sum.turned_away += a.turned_away;
            sum.ran_out += a.ran_out;
            sum.drawn_today += a.drawn_today;
        }
        (sum, self.s.stock.iter().sum())
    }
    /// The conservation invariant: every serving that ever came to a counter
    /// is on it, or was served, packed or spoiled.
    pub fn food_audit(&self) -> Result<(), String> {
        if self.s.food.len() != self.s.stock.len() {
            return Err("food ledger does not cover every counter".into());
        }
        for (k, (a, &on_hand)) in self.s.food.iter().zip(&self.s.stock).enumerate() {
            if a.inflow() != on_hand + a.outflow() || a.aged > on_hand {
                return Err(format!(
                    "food ledger out of balance at {}: in {} (opening {} + provisioned {} + landed {}) against on hand {} + served {} + packed {} + spoiled {}, aged {}",
                    self.s.data.objects[k].key,
                    a.inflow(),
                    a.opening,
                    a.provisioned,
                    a.landed,
                    on_hand,
                    a.served,
                    a.packed,
                    a.spoiled,
                    a.aged
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn food_ledger_balances_over_a_week_and_nothing_resets() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.food_audit().unwrap();
        for day in 1..=7 {
            sim.advance(day * 1440);
            sim.food_audit().unwrap();
        }
        let (sum, on_hand) = sim.food_totals();
        assert!(sum.served > 0, "nobody was served");
        assert_eq!(sum.inflow(), on_hand + sum.outflow());
        // Deterministic per seed.
        let mut again = Sim::new(42, VILLAGE);
        again.advance(7 * 1440);
        assert_eq!(again.food_accounts(), sim.food_accounts());
    }

    #[test]
    fn leftovers_carry_a_day_then_spoil_in_a_fresh_kitchen() {
        let mut sim = Sim::new(42, VILLAGE);
        let k = sim.s.data.index.towns[0].primary;
        let opening = sim.s.stock[k];
        assert!(opening > 4);
        // Nobody ate: yesterday's stays on the counter and little is cooked.
        sim.food_dawn();
        assert_eq!(sim.s.stock[k], opening, "yesterday's stays, nothing resets");
        assert_eq!(sim.s.food[k].aged, opening);
        assert!(sim.draw_food(0, k, false));
        assert_eq!(sim.s.food[k].aged, opening - 1, "oldest goes first");
        // Two dawns old is thrown out, and the cook cooks for the custom seen.
        sim.food_dawn();
        assert_eq!(sim.s.food[k].spoiled, opening - 1);
        let mark = sim.s.data.objects[k].supply * sim.agents.len();
        assert_eq!(sim.s.stock[k], 3.clamp(mark / 4, mark));
        sim.food_audit().unwrap();
    }
}
