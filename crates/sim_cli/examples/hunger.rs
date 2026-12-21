//! Hunger diagnostic. Usage:
//! cargo run --release -p sim_cli --example hunger -- [seed] [days] [residents]
//! Use `42 30 15` for the seed, duration and roster of `sim_core::tests::month`.
//! Reproduces the kernel's own unmet hunger checks (the kernel adds one to `Agent::hungry` for
//! every completed activity that ends with hunger above 430), groups the consecutive checks of
//! one resident into one episode, and names what that resident last ate, last failed to do and
//! was carrying when the episode opened. Read only: the kernel is never written to, and the
//! totals printed here are the totals the kernel keeps.
use sim_core::*;
use std::collections::BTreeMap;

/// Where a portion is wrapped, where it is eaten, and where the island counts a
/// check. The question this answers is not how many meals are eaten but whether
/// the extra portion arrives before the hour the body crosses the threshold.
#[derive(Default)]
struct Trace {
    /// Completed meals by hour, told apart by where the food came from.
    pack_hour: [u64; 24],
    use_hour: [u64; 24],
    ate_hour: [u64; 24],
    /// Episode openings and the checks they carry, by hour of the day.
    open_hour: [u64; 24],
    open_checks: [u64; 24],
    /// A portion wrapped by hands with no bag of their own: the population the
    /// draft patch reaches, since everyone else could already pack at will.
    packs: u64,
    pack_no_bag: u64,
    uses: u64,
    ate: u64,
    /// The state of the body at the minute a carried portion is eaten. Hunger
    /// is read after the meal, so it is the level the portion was spent on.
    use_hunger: u64,
    use_relief: u64,
    use_under_threshold: u64,
    /// The minutes a wrapped portion spends in hand before it is eaten.
    carried_minutes: u64,
    carried_count: u64,
    /// Checks counted on a resident-day that had already wrapped its portion,
    /// against the checks counted before any portion was wrapped that day.
    checks_after_pack: u64,
    checks_before_pack: u64,
    checks_after_pack_morning: u64,
    checks_before_pack_morning: u64,
    /// Where the episode stood when it opened.
    opens: u64,
    open_hunger: u64,
    open_before_first_meal: u64,
    open_before_first_pack: u64,
    open_with_meal_in_hand: u64,
    failures: BTreeMap<String, u64>,
    /// The counter's own shelf through the breakfast hours, in servings.
    counter_minutes: u64,
    counter_zero: u64,
    counter_stock: u64,
}

impl Trace {
    fn hour(minute: Minute) -> usize {
        ((minute % 1440) / 60) as usize
    }
}

/// The last meal, the last packed portion and the last failed plan of one resident.
#[derive(Default, Clone)]
struct Memory {
    /// Minute, dish, place, and whether a counter served it.
    meal: Option<(Minute, String, String, bool)>,
    packed: Option<(Minute, String, String)>,
    failed: Option<(Minute, String, String)>,
}

/// One run of checks: a resident stays in the episode while hunger stays above 430.
struct Episode {
    resident: Id,
    name: String,
    start: Minute,
    end: Minute,
    checks: u64,
    peak: i32,
    room: String,
    doing: String,
    bound_for: String,
    cause: String,
    kind: String,
    meal: String,
    carried: String,
}

fn clock(now: Minute) -> String {
    format!(
        "day {} {:02}:{:02}",
        now / 1440,
        (now % 1440) / 60,
        now % 60
    )
}

fn place(sim: &Sim, room: Id) -> String {
    let data = &sim.state().data;
    let at = &data.rooms[room];
    format!(
        "{}, {}",
        at.name,
        data.settlements[data.district(room)].name
    )
}

/// The meal portions in the resident's own hands and bags.
fn carried(sim: &Sim, i: Id) -> String {
    let data = &sim.state().data;
    let held: Vec<String> = sim
        .get(i)
        .inventory
        .iter()
        .zip(&data.items)
        .filter(|(slot, item)| slot.count > 0 && item.category == "meal")
        .map(|(slot, item)| format!("{}x {}", slot.count, item.name))
        .collect();
    if held.is_empty() {
        "nothing".into()
    } else {
        held.join(", ")
    }
}

/// The dish named by an `ate`, `use` or `packed` line.
fn dish(detail: &str) -> String {
    detail
        .strip_prefix("Ate ")
        .or_else(|| detail.strip_prefix("consumed "))
        .or_else(|| detail.strip_prefix("Packed "))
        .unwrap_or(detail)
        .split(" at ")
        .next()
        .unwrap_or(detail)
        .to_string()
}

/// Why the resident was standing hungry, and the category the histogram sorts it into.
fn cause(now: Minute, mem: &Memory) -> (String, String) {
    if let Some((then, reason, place)) = &mem.failed
        && now.saturating_sub(*then) <= 240
    {
        return (
            format!("{reason} at {place} {} min before", now - then),
            format!("{reason} within 4 h"),
        );
    }
    if let Some((then, _, place, counter)) = &mem.meal {
        let what = if *counter { "counter" } else { "carried" };
        let age = now - then;
        return (
            format!("no failure in 4 h; last {what} meal at {place} {age} min ago"),
            format!("no failure in 4 h; {what} meal {} h ago", age / 60),
        );
    }
    (
        "no failure in 4 h and no meal on record".into(),
        "no failure in 4 h and no meal on record".into(),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let parse = |a: Option<String>, default: u64| -> Result<u64, Box<dyn std::error::Error>> {
        Ok(match a {
            Some(text) => text.parse()?,
            None => default,
        })
    };
    let seed = parse(args.next(), 42)?;
    let days = parse(args.next(), 365)?;
    let residents = usize::try_from(parse(args.next(), VILLAGE as u64)?)?;
    if residents < 15 {
        return Err("the simulation requires at least 15 residents".into());
    }
    let mut sim = Sim::new(seed, residents);
    let people = sim.state().data.people.len();
    let end = days * 1440;
    let mut hunger = Vec::new();
    let mut mem = Vec::new();
    let mut open: Vec<Option<Episode>> = Vec::new();
    for i in 0..people {
        hunger.push(sim.get(i).hunger);
        mem.push(Memory::default());
        open.push(None);
    }
    let mut episodes: Vec<Episode> = vec![];
    let mut trace = Trace::default();
    // What each resident has already done with their own day, in day units.
    let mut packed_day = vec![u64::MAX; people];
    let mut meal_day = vec![u64::MAX; people];
    let mut packed_at = vec![None::<Minute>; people];
    // The counters the island serves from, so the shelf can be read each minute.
    // A counter is the object with a menu and chairs in front of it.
    let counters: Vec<Id> = sim
        .state()
        .data
        .objects
        .iter()
        .enumerate()
        .filter(|(_, object)| !object.meals.is_empty())
        .map(|(k, _)| k as Id)
        .collect();
    let mut by_act: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_cause: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_person: BTreeMap<Id, u64> = BTreeMap::new();
    let mut checks = 0u64;
    let mut last_id = 0u64;
    for now in 1..=end {
        sim.advance(now);
        sim.check();
        let day = now / 1440;
        let hour = Trace::hour(now);
        // The breakfast hours, read at the counter: a wrapped portion is a
        // serving the shelf no longer holds for the resident behind it.
        if (360..600).contains(&(now % 1440)) {
            for &k in &counters {
                trace.counter_minutes += 1;
                let shelf = sim.state().stock[k as usize];
                if shelf == 0 {
                    trace.counter_zero += 1;
                }
                trace.counter_stock += shelf as u64;
            }
        }
        let fresh: Vec<Event> = sim
            .state()
            .events
            .iter()
            .rev()
            .take_while(|e| e.id > last_id)
            .cloned()
            .collect();
        last_id = sim.state().stats.events;
        let mut done = vec![0u64; people];
        for e in fresh.into_iter().rev() {
            let i = e.actor;
            match (e.system.as_str(), e.kind.as_str()) {
                ("activity", "complete") => {
                    if e.detail == "Wake" {
                        continue;
                    }
                    done[i] += 1;
                    if e.detail == "Eat"
                        && let Payload::Activity { object, .. } = &e.payload
                    {
                        let at = place(&sim, e.room);
                        mem[i].meal =
                            Some((e.time, "a served portion".into(), at, object.is_some()));
                    }
                }
                ("items", "ate") => {
                    let at = place(&sim, e.room);
                    mem[i].meal = Some((e.time, dish(&e.detail), at, true));
                    meal_day[i] = day;
                    trace.ate += 1;
                    trace.ate_hour[hour] += 1;
                }
                ("items", "use") => {
                    let at = place(&sim, e.room);
                    mem[i].meal = Some((e.time, dish(&e.detail), at, false));
                    meal_day[i] = day;
                    // A portion eaten out of hand: where the day was, how empty
                    // the body was, and how long the portion had been carried.
                    if let Payload::Item { item, .. } = e.payload {
                        let relief = sim.state().data.items[item as usize].hunger as u64;
                        trace.uses += 1;
                        trace.use_hour[hour] += 1;
                        trace.use_relief += relief;
                        let after = sim.get(i).hunger.max(0) as u64;
                        // The level the portion was spent on, read back across
                        // the relief it just gave.
                        let before = after.saturating_add(relief);
                        trace.use_hunger += before;
                        if before < 430 {
                            trace.use_under_threshold += 1;
                        }
                        if let Some(then) = packed_at[i].take() {
                            trace.carried_minutes += e.time.saturating_sub(then);
                            trace.carried_count += 1;
                        }
                    }
                }
                ("items", "packed") => {
                    let at = place(&sim, e.room);
                    mem[i].packed = Some((e.time, dish(&e.detail), at));
                    packed_day[i] = day;
                    packed_at[i] = Some(e.time);
                    trace.packs += 1;
                    trace.pack_hour[hour] += 1;
                    if sim.carried_capacity(i) == 0 {
                        trace.pack_no_bag += 1;
                    }
                }
                ("activity", "failed") => {
                    let at = place(&sim, e.room);
                    mem[i].failed = Some((e.time, e.detail.clone(), at));
                    *trace.failures.entry(e.detail.clone()).or_default() += 1;
                }
                _ => {}
            }
        }
        for i in 0..people {
            let now_hunger = sim.get(i).hunger;
            let was = hunger[i];
            let at = if now_hunger > 430 { done[i] } else { 0 };
            if at > 0 {
                checks += at;
                *by_act.entry(format!("{:?}", sim.get(i).act)).or_default() += at;
                *by_person.entry(i).or_default() += at;
                // The same resident-day, split by whether the portion in the bag
                // had already been wrapped when the check was counted.
                let packed = packed_day[i] == day;
                if packed {
                    trace.checks_after_pack += at;
                    if hour < 12 {
                        trace.checks_after_pack_morning += at;
                    }
                } else {
                    trace.checks_before_pack += at;
                    if hour < 12 {
                        trace.checks_before_pack_morning += at;
                    }
                }
            }
            if now_hunger > 430 && was <= 430 {
                let (why, kind) = cause(now, &mem[i]);
                trace.opens += 1;
                trace.open_hour[hour] += 1;
                trace.open_checks[hour] += at;
                trace.open_hunger += now_hunger.max(0) as u64;
                if meal_day[i] != day {
                    trace.open_before_first_meal += 1;
                }
                if packed_day[i] != day {
                    trace.open_before_first_pack += 1;
                }
                if sim.get(i).packed.is_some() {
                    trace.open_with_meal_in_hand += 1;
                }
                let meal = match &mem[i].meal {
                    Some((then, dish, place, counter)) => format!(
                        "{dish} at {place} {} min ago, {}",
                        now - then,
                        if *counter { "at a counter" } else { "carried" }
                    ),
                    None => "no meal on record".into(),
                };
                let packed = match &mem[i].packed {
                    Some((then, dish, place)) => {
                        format!("{dish} at {place} {} min ago", now - then)
                    }
                    None => "never packed a meal".into(),
                };
                let (room, doing, bound_for) = (
                    place(&sim, sim.get(i).room),
                    format!("{:?}", sim.get(i).act),
                    place(&sim, sim.get(i).target),
                );
                open[i] = Some(Episode {
                    resident: i,
                    name: sim.state().data.people[i].name.clone(),
                    start: now,
                    end: now,
                    checks: at,
                    peak: now_hunger,
                    room,
                    doing,
                    bound_for,
                    cause: why,
                    kind,
                    meal,
                    carried: format!("{}; last packed {packed}", carried(&sim, i)),
                });
            } else if now_hunger > 430 {
                if let Some(episode) = open[i].as_mut() {
                    episode.checks += at;
                    episode.end = now;
                    episode.peak = episode.peak.max(now_hunger);
                }
            }
            if at > 0 {
                if let Some(episode) = open[i].as_ref() {
                    *by_cause.entry(episode.kind.clone()).or_default() += at;
                }
            }
            if was > 430 && now_hunger <= 430 {
                if let Some(episode) = open[i].take() {
                    episodes.push(episode);
                }
            }
            hunger[i] = now_hunger;
        }
    }
    for episode in open.into_iter().flatten() {
        episodes.push(episode);
    }
    let kernel: u64 = (0..people).map(|i| sim.get(i).hungry).sum();
    let repeated: Vec<u64> = episodes
        .iter()
        .filter(|e| e.checks > 1)
        .map(|e| e.checks)
        .collect();
    println!(
        "hunger seed={seed} days={days} people={people} minute={end} checks={checks} kernel_checks={kernel}"
    );
    println!(
        "episodes={} residents_with_checks={} checks_in_one_episode={} repeated_episodes={} repeated_checks={} peak={}",
        episodes.len(),
        by_person.len(),
        repeated.iter().max().unwrap_or(&0),
        repeated.len(),
        repeated.iter().sum::<u64>(),
        episodes.iter().map(|e| e.peak).max().unwrap_or(0),
    );
    for (name, count) in &by_act {
        println!("by activity  {name:8} {count}");
    }
    let mut causes: Vec<_> = by_cause.into_iter().collect();
    causes.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (name, count) in &causes {
        println!("by cause     {name:58} {count}");
    }
    let mut names: Vec<_> = by_person.into_iter().collect();
    names.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (i, count) in names.iter().take(10) {
        println!(
            "by resident  {:14} {count:>3} checks",
            sim.state().data.people[*i].name
        );
    }
    episodes.sort_by(|a, b| {
        b.checks
            .cmp(&a.checks)
            .then(a.start.cmp(&b.start))
            .then(a.resident.cmp(&b.resident))
    });
    for episode in episodes.iter().take(15) {
        println!(
            "episode {} -> {} | {} at {} doing {doing} bound for {bound} | checks={} peak={} carried: {carried}\n          cause: {cause}\n          last meal: {meal}",
            clock(episode.start),
            clock(episode.end),
            episode.name,
            episode.room,
            episode.checks,
            episode.peak,
            doing = episode.doing,
            bound = episode.bound_for,
            carried = episode.carried,
            cause = episode.cause,
            meal = episode.meal,
        );
    }
    let mean = |sum: u64, over: u64| if over == 0 { 0 } else { sum / over };
    let hours = |list: &[u64; 24]| -> String {
        (0..24)
            .filter(|h| list[*h] > 0)
            .map(|h| format!("{h:02}:{}", list[h]))
            .collect::<Vec<_>>()
            .join(" ")
    };
    println!("trace  seed={seed} days={days}");
    println!(
        "trace  packed={} by_hands_without_a_bag={} carried_meals_eaten={} counter_meals={}",
        trace.packs, trace.pack_no_bag, trace.uses, trace.ate
    );
    let weighted = |list: &[u64; 24]| -> u64 {
        let total: u64 = list.iter().sum();
        if total == 0 {
            0
        } else {
            (0..24).map(|h| h as u64 * list[h]).sum::<u64>() / total
        }
    };
    println!(
        "trace  mean hour wrapped {:02}:00, eaten from hand {:02}:00, at a counter {:02}:00",
        weighted(&trace.pack_hour),
        weighted(&trace.use_hour),
        weighted(&trace.ate_hour)
    );
    println!("trace  hours wrapped  {}", hours(&trace.pack_hour));
    println!("trace  hours eaten    {}", hours(&trace.use_hour));
    println!("trace  hours at counter {}", hours(&trace.ate_hour));
    println!(
        "trace  minutes carried mean={}  hunger when eaten mean={} relief mean={} eaten_below_430={}/{}",
        mean(trace.carried_minutes, trace.carried_count),
        mean(trace.use_hunger, trace.uses),
        mean(trace.use_relief, trace.uses),
        trace.use_under_threshold,
        trace.uses
    );
    println!(
        "trace  checks on a day with no portion wrapped yet={} (before noon {}) | with the portion already wrapped={} (before noon {})",
        trace.checks_before_pack,
        trace.checks_before_pack_morning,
        trace.checks_after_pack,
        trace.checks_after_pack_morning
    );
    println!(
        "trace  episodes={} mean_hunger_at_open={} opened_before_the_days_first_meal={} opened_before_the_days_first_wrap={} opened_with_a_portion_in_hand={}",
        trace.opens,
        mean(trace.open_hunger, trace.opens),
        trace.open_before_first_meal,
        trace.open_before_first_pack,
        trace.open_with_meal_in_hand
    );
    println!(
        "trace  episode openings by hour  {}",
        hours(&trace.open_hour)
    );
    println!(
        "trace  checks by hour of opening {}",
        hours(&trace.open_checks)
    );
    println!(
        "trace  counter shelf over 06:00-10:00: mean servings={} empty_minutes={} of {}",
        mean(trace.counter_stock, trace.counter_minutes),
        trace.counter_zero,
        trace.counter_minutes
    );
    for (reason, count) in &trace.failures {
        println!("trace  failure {reason:22} {count}");
    }
    Ok(())
}
