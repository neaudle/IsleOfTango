use crate::console::Keys as _;
use super::*;
use crate::chronicle::DAY;

pub(super) fn next_clock(now: u64, clock: u64) -> u64 {
    let today = now / DAY * DAY + clock;
    if today > now { today } else { today + DAY }
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];

/// Month (1 to 12) and day of the month of an island minute.
fn month_day(minute: u64) -> (usize, u32) {
    let date = calendar(minute);
    let mut parts = date.split([' ', '-']).skip(1);
    let mut next = || parts.next().and_then(|n| n.parse::<u32>().ok()).unwrap_or(1);
    (next() as usize, next())
}

fn date_words(minute: u64) -> String {
    let (month, day) = month_day(minute);
    format!("{} {day}", MONTHS[(month - 1).min(11)])
}

fn when(now: u64, target: u64) -> String {
    let day = match (target / DAY).saturating_sub(now / DAY) {
        0 => "Today".to_owned(),
        1 => "Tomorrow".to_owned(),
        _ => date_words(target),
    };
    format!("{day} {}", time_of_day(target))
}

/// The first minute after `now` at which the sun is above the horizon after
/// being below it: the real sunrise of the season, late in winter.
pub(super) fn next_sunrise(now: u64) -> u64 {
    let up = |m: u64| crate::scene::solar_elevation(m) >= 0.;
    (now + 1..now + 2 * DAY).find(|&m| up(m) && !up(m - 1)).unwrap_or(now + DAY)
}

/// Sunrise on the day `days` after today.
fn sunrise_in(now: u64, days: u64) -> u64 {
    next_sunrise((now / DAY + days) * DAY)
}

/// The first day of each coming season, soonest first, as days from today.
fn seasons(now: u64) -> Vec<(&'static str, u64)> {
    (1..=366)
        .filter_map(|ahead| {
            let name = match month_day((now / DAY + ahead) * DAY) {
                (3, 1) => "Spring",
                (6, 1) => "Summer",
                (9, 1) => "Autumn",
                (12, 1) => "Winter",
                _ => return None,
            };
            Some((name, ahead))
        })
        .take(4)
        .collect()
}

/// How long the island needs to live through `minutes` flat out, from what
/// its last simulated minutes cost (microseconds each).
fn wait_words(minutes: u64, cost: f64) -> Option<String> {
    let seconds = minutes as f64 * cost / 1e6;
    match seconds {
        s if !(s >= 20.) => None,
        s if s < 90. => Some(format!("about {} s of waiting", (s / 10.).round() * 10.)),
        s => Some(format!("about {} min of waiting", (s / 60.).round())),
    }
}

fn left(now: u64, target: u64, cost: f64) -> String {
    let minutes = target.saturating_sub(now);
    let span = match minutes {
        m if m < 3 * 60 => format!("{m} min left"),
        m if m < 2 * DAY => format!("{} h left", m / 60),
        m => format!("{} days left", m / DAY),
    };
    match wait_words(minutes, cost).filter(|_| minutes >= DAY) {
        Some(wait) => format!("{span} · {wait}"),
        None => span,
    }
}

fn activity(act: sim_core::Act) -> &'static str {
    match act {
        sim_core::Act::Travel => "Travelling",
        sim_core::Act::Fetch => "Fetching",
        sim_core::Act::Supply => "Delivering supplies",
        _ => why::act_word(act),
    }
}

fn watch_status(from: Act, current: Act, remaining: Option<u64>) -> String {
    let label = activity(from);
    match remaining {
        Some(minutes) => format!("{label} · up to {minutes} min left"),
        None if current != from => format!("{label} → {}", activity(current)),
        None => format!("{label} · one day reached"),
    }
}

/// What an automatic run is waiting for: its words, the resident it watches
/// and whether it is still running. While it runs there is nothing to choose.
pub(super) fn status(feed: &Feed) -> Option<(String, Option<usize>, bool)> {
    let now = feed.view.minute;
    if let Some(target) = feed.view.stop_at {
        return Some((format!("Until {} · {}", when(now, target), left(now, target, feed.view.cost)), None, true));
    }
    let goal = feed.view.activity_watch?;
    let person = &feed.data.people[goal.resident];
    let running = feed.view.speed != 0;
    if !person.is_active() {
        return Some((format!("{} · No longer active", person.name), None, running));
    }
    let status = watch_status(
        goal.from,
        feed.view.poses[goal.resident].act,
        running.then_some(goal.deadline.saturating_sub(now)),
    );
    Some((format!("{} · {status}", person.name), Some(goal.resident), running))
}

/// The choices of the Skip ahead menu.
pub(super) fn choices(ui: &mut egui::Ui, feed: &Feed, v: &mut View) {
    let now = feed.view.minute;
    ui.weak("The island runs flat out, then pauses.");
    let i = v.selected;
    if let Some(person) = feed.data.people.get(i).filter(|p| p.is_active()) {
        let from = feed.view.poses[i].act;
        if ui.key(format!("Until {} does something else", person.name))
            .on_hover_text(format!("{} now. Gives up after one day.", activity(from)))
            .clicked()
        {
            let watch = ActivityWatch { resident: i, from, deadline: now + DAY };
            if feed.input.try_send(Cmd::WatchActivity(watch)).is_ok() {
                ui.close();
            }
        }
        ui.separator();
    }
    let saving = v.saves.enabled;
    let mut run = |ui: &mut egui::Ui, label: String, hint: &str, target: u64, checkpoint: bool| {
        let mut button = ui.key(label);
        if !hint.is_empty() {
            button = button.on_hover_text(hint);
        }
        if button.clicked()
            && (!checkpoint || crate::saves::before_skip(feed, v))
            && feed.input.try_send(Cmd::RunUntil(target)).is_ok() {
            ui.close();
        }
    };
    let sunrise = next_sunrise(now);
    run(ui, format!("Sunrise   ·   {}", when(now, sunrise)), "When the sun clears the horizon: later in winter, early in summer.", sunrise, false);
    run(ui, format!("An hour   ·   {}", when(now, now + 60)), "", now + 60, false);
    run(ui, format!("A day   ·   {}", when(now, now + DAY)), "", now + DAY, false);

    // Any hour of the day: the next time the clock shows it.
    ui.separator();
    ui.weak("To an hour of the day");
    let id = egui::Id::new("skip ahead hour");
    let mut hour = ui.data(|d| d.get_temp::<u64>(id)).unwrap_or(12);
    ui.horizontal(|ui| {
        ui.spacing_mut().slider_width = 150.;
        ui.add(egui::Slider::new(&mut hour, 0..=23).show_value(false))
            .on_hover_text("Choose the hour to skip to");
        let target = next_clock(now, hour * 60);
        let day = if target / DAY == now / DAY { "Today" } else { "Tomorrow" };
        run(ui, format!("{}   ·   {day}", time_of_day(target)), "", target, false);
    });
    ui.data_mut(|d| d.insert_temp(id, hour));

    // A later date: the island lives through every day in between, so this
    // takes real time. It arrives at that day's sunrise.
    ui.separator();
    ui.weak("To the sunrise of a later day or season");
    if saving {
        ui.weak("Season and 90+ day skips save first.");
    }
    let id = egui::Id::new("skip ahead days");
    let mut days = ui.data(|d| d.get_temp::<u64>(id)).unwrap_or(7);
    let cost = feed.view.cost;
    let lived = |target: u64| {
        let wait = wait_words(target - now, cost).map(|w| format!(" Takes {w}.")).unwrap_or_default();
        format!("The island lives through every day until then.{wait}")
    };
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut days).range(2..=365).suffix(" days"))
            .on_hover_text("Drag or type how many days to skip");
        let target = sunrise_in(now, days);
        run(ui, format!("To {}", date_words(target)), &lived(target), target, days >= 90);
    });
    ui.data_mut(|d| d.insert_temp(id, days));
    ui.horizontal(|ui| {
        for (name, ahead) in seasons(now) {
            let target = sunrise_in(now, ahead);
            run(ui, name.to_owned(), &format!("{}, in {ahead} days. {}", date_words(target), lived(target)), target, true);
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timeout_is_distinct_from_a_change() {
        assert_eq!(watch_status(Act::Sleep, Act::Sleep, None), "Sleeping · one day reached");
        assert_eq!(watch_status(Act::Sleep, Act::Travel, None), "Sleeping → Travelling");
    }

    #[test]
    fn clock_targets_are_strictly_in_the_future() {
        assert_eq!(next_clock(DAY + 359, 360), DAY + 360);
        assert_eq!(next_clock(DAY + 360, 360), 2 * DAY + 360);
        assert_eq!(next_clock(DAY - 1, 0), DAY);
        assert_eq!(when(DAY - 1, DAY), "Tomorrow 00:00");
        assert_eq!(when(0, 59 * DAY + 600), "March 1 10:00");
    }

    #[test]
    fn sunrise_follows_the_season() {
        // Day 0 is the first of January: the sun is late, and by midsummer early.
        let winter = next_sunrise(0);
        let summer = next_sunrise(171 * DAY) - 171 * DAY;
        assert!((8 * 60..9 * 60 + 30).contains(&winter), "{winter}");
        assert!((3 * 60..5 * 60).contains(&summer), "{summer}");
        // Asked at sunrise itself, the answer is tomorrow's.
        assert!(next_sunrise(winter) > winter + DAY - 10);
        assert_eq!(sunrise_in(600, 7) / DAY, 7);
    }

    #[test]
    fn the_four_coming_seasons_start_on_the_first_of_their_month() {
        let ahead = seasons(5 * DAY);
        assert_eq!(ahead.iter().map(|s| s.0).collect::<Vec<_>>(), ["Spring", "Summer", "Autumn", "Winter"]);
        assert_eq!(ahead[0].1, 59 - 5);
        assert_eq!(date_words((5 + ahead[1].1) * DAY), "June 1");
    }

    #[test]
    fn a_long_run_says_how_long_it_takes() {
        assert_eq!(left(0, 90, 3000.), "90 min left");
        assert_eq!(left(0, 30 * DAY, 3000.), "30 days left · about 2 min of waiting");
        assert_eq!(wait_words(60, 3000.), None);
    }
}
