//! Fold kernel events while they are still in the bounded ring.
use crate::Result;
use sim_core::*;
use std::collections::BTreeMap;

// The kernel ring retains the last 4,096 events, so a consumer that reads every
// event has to advance in a chunk that stays inside that window at any roster size.
// Six hours fit the 89 authored residents; the default roster is three times
// that, so it advances two hours at a time.
pub(super) fn audit_chunk(people: usize) -> u64 {
    (120 * VILLAGE as u64 / people.max(1) as u64).clamp(1, 360)
}
fn pairs(counts: &BTreeMap<String, u64>) -> String {
    let text: Vec<_> = counts
        .iter()
        .map(|(name, count)| format!("{name}={count}"))
        .collect();
    if text.is_empty() {
        "-".into()
    } else {
        text.join(" ")
    }
}
/// Shortage and needs totals folded from the live event stream. Read only: the
/// kernel is never written to and the report is ordered and seed deterministic.
#[derive(Default, PartialEq)]
pub(super) struct Audit {
    seen: u64,
    first: Minute,
    last: Minute,
    acts: BTreeMap<String, u64>,
    meals: BTreeMap<Id, u64>,
    meals_without_service: u64,
    failures: BTreeMap<String, u64>,
    signs: BTreeMap<String, u64>,
    deliveries: BTreeMap<String, u64>,
    shares: u64,
    stock: Vec<usize>,
    samples: u64,
}
impl Audit {
    pub(super) fn new(sim: &Sim) -> Self {
        Self {
            stock: sim.state().stock.clone(),
            ..Self::default()
        }
    }

    /// Fold every event appended since the previous call.
    pub(super) fn absorb(&mut self, sim: &Sim, prior: u64) -> Result<()> {
        let fresh = sim.state().stats.events - prior;
        if fresh > sim.state().events.len() as u64 {
            return Err("history buffer exceeded".into());
        }
        for e in sim.state().events.iter().rev().take(fresh as usize).rev() {
            if self.seen == 0 {
                self.first = e.time
            }
            self.last = e.time;
            match (e.system.as_str(), e.kind.as_str(), &e.payload) {
                (
                    "activity",
                    "complete",
                    Payload::Activity {
                        act,
                        object,
                        // What the pastime was, and whether it rained on the
                        // resident at it, is the report's business, not the
                        // audit's: the detail line already carries the room.
                        hobby: _,
                        precip: _,
                    },
                ) => {
                    *self.acts.entry(e.detail.clone()).or_default() += 1;
                    if *act == Act::Eat {
                        if let Some(service) = object {
                            *self.meals.entry(*service).or_default() += 1;
                        } else {
                            self.meals_without_service += 1;
                        }
                    }
                }
                ("activity", "failed", _)
                | (
                    "chore",
                    "failed",
                    Payload::Chore {
                        stage: ChoreStage::Failed,
                        ..
                    },
                ) => *self.failures.entry(e.detail.clone()).or_default() += 1,
                ("perception", "read sign", Payload::Service { closed, .. }) => {
                    *self.signs.entry(format!("closed={closed}")).or_default() += 1
                }
                (
                    "resources",
                    "harvest",
                    Payload::Harvest {
                        kg, destination, ..
                    },
                ) => {
                    // A zero-kg harvest records an attempted delivery to no room.
                    let room = destination
                        .map_or("-".into(), |room| sim.state().data.rooms[room].key.clone());
                    *self.deliveries.entry(room).or_default() += *kg as u64
                }
                ("social", "share", _) => self.shares += 1,
                _ => {}
            }
        }
        self.seen += fresh;
        if self.stock.len() == sim.state().stock.len() {
            for (j, meals) in sim.state().stock.iter().enumerate() {
                self.stock[j] = self.stock[j].min(*meals)
            }
        } else {
            self.stock = sim.state().stock.clone()
        }
        self.samples += 1;
        Ok(())
    }
    pub(super) fn report(&self, sim: &Sim, chunk: u64) {
        println!(
            "audit seed={} minute={} people={} events={} folded={} window={}-{} chunk={}",
            sim.state().seed,
            sim.state().clock.now,
            sim.state().data.people.len(),
            sim.state().stats.events,
            self.seen,
            self.first,
            self.last,
            chunk
        );
        println!("audit activity {}", pairs(&self.acts));
        println!("audit failure {}", pairs(&self.failures));
        println!(
            "audit perception {} social_shares={}",
            pairs(&self.signs),
            self.shares
        );
        println!("audit delivery_kg {}", pairs(&self.deliveries));
        println!("audit meals_without_service={}", self.meals_without_service);
        for (j, o) in sim.state().data.objects.iter().enumerate() {
            println!(
                "audit service key={} settlement={} slots={} meals={} stock={} min_stock={} samples={}",
                o.key,
                sim.state().data.settlements[sim.state().data.district(o.room)].name,
                o.slots,
                self.meals.get(&j).copied().unwrap_or_default(),
                sim.state().stock[j],
                self.stock[j],
                self.samples
            );
        }
        for (j, r) in sim.state().data.resources.iter().enumerate() {
            println!(
                "audit resource name={} origin={:?} landmark={} kg={}/{} renew={} harvested={} store={}",
                r.name,
                r.origin,
                sim.state().data.landmarks[r.site].name,
                sim.state().resources[j].source,
                r.limit,
                r.renew,
                sim.state().stats.harvested[j],
                sim.state().resources[j].stored
            );
        }
        for (j, t) in sim.state().data.settlements.iter().enumerate() {
            let local: Vec<_> = sim
                .state()
                .data
                .people
                .iter()
                .filter(|p| p.machine.is_none() && sim.state().data.district(p.home) == j)
                .collect();
            let range = |act: Act| {
                let counts: Vec<_> = local
                    .iter()
                    .map(|p| sim.get(p.id).counts.get(&act).copied().unwrap_or_default())
                    .collect();
                (
                    counts.iter().min().copied().unwrap_or_default(),
                    counts.iter().max().copied().unwrap_or_default(),
                )
            };
            let meals = range(Act::Eat);
            let sleeps = range(Act::Sleep);
            let work = range(Act::Work);
            println!(
                "audit needs settlement={} biological={} hungry_checks={} peak_hunger={} meals={}-{} sleeps={}-{} work={}-{}",
                t.name,
                local.len(),
                local.iter().map(|p| sim.get(p.id).hungry).sum::<u64>(),
                local
                    .iter()
                    .map(|p| sim.get(p.id).hunger)
                    .max()
                    .unwrap_or_default(),
                meals.0,
                meals.1,
                sleeps.0,
                sleeps.1,
                work.0,
                work.1
            );
        }
        println!(
            "audit crossings={} reroutes={} heeded={} conditions={:?}",
            sim.state().stats.crossings,
            sim.state().stats.reroutes,
            sim.state().stats.heeded,
            sim.weather()
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn audited(seed: u64, people: usize, minutes: u64, chunk: u64) -> (Audit, Sim) {
        let mut sim = Sim::new(seed, people);
        let mut audit = Audit::default();
        let mut prior = 0;
        while sim.state().clock.now < minutes {
            let until = minutes.min(sim.state().clock.now + chunk);
            sim.advance(until);
            audit.absorb(&sim, prior).unwrap();
            prior = sim.state().stats.events;
        }
        (audit, sim)
    }
    #[test]
    fn audit_folds_every_event_without_touching_the_kernel() {
        let (audit, run) = audited(42, 15, 4320, audit_chunk(15));
        let mut plain = Sim::new(42, 15);
        plain.advance(4320);
        assert_eq!(audit.seen, run.state().stats.events);
        assert!(audit.first > 0 && audit.first < audit.last);
        assert!((4000..=4320).contains(&audit.last));
        let meals: u64 = (0..15).map(|i| run.get(i).counts[&Act::Eat]).sum();
        assert!(meals > 0);
        assert_eq!(audit.acts["Eat"], meals);
        let service_meals = audit.meals.values().sum::<u64>();
        assert!(service_meals > 0 && audit.meals_without_service > 0);
        assert_eq!(service_meals + audit.meals_without_service, meals);
        assert_eq!(
            audit.failures.values().sum::<u64>(),
            run.state().stats.failed,
            "{:?}",
            audit.failures
        );
        assert!(audit.deliveries.values().sum::<u64>() > 0);
        assert_eq!(
            serde_json::to_vec(&run.save_view()).unwrap(),
            serde_json::to_vec(&plain.save_view()).unwrap()
        );
    }
    #[test]
    fn audit_totals_ignore_chunk_size() {
        let (daily, _) = audited(7, 15, 2880, 1440);
        let (quarter, _) = audited(7, 15, 2880, 360);
        assert_eq!(daily.seen, quarter.seen);
        assert_eq!(daily.acts, quarter.acts);
        assert_eq!(daily.failures, quarter.failures);
        assert_eq!(daily.signs, quarter.signs);
        assert_eq!(daily.deliveries, quarter.deliveries);
        assert_eq!(daily.meals, quarter.meals);
        assert_eq!(daily.meals_without_service, quarter.meals_without_service);
        assert_eq!(daily.shares, quarter.shares);
        assert!(daily.acts.contains_key("Eat"));
        assert!(
            daily.failures.is_empty() == quarter.failures.is_empty(),
            "{:?} {:?}",
            daily.failures,
            quarter.failures
        );
    }
    #[test]
    fn audit_stops_when_the_kernel_ring_drops_events() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut audit = Audit::default();
        for _ in 0..4 {
            let now = sim.state().clock.now;
            sim.advance(now + 1440);
            if audit.absorb(&sim, 0).is_err() {
                return;
            }
        }
        panic!("the audit accepted a chunk larger than the event ring")
    }
}
