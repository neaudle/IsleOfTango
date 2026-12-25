use super::*;
use crate::chronicle::DAY;

fn next_clock(now: u64, clock: u64) -> u64 {
    let today = now / DAY * DAY + clock;
    if today > now { today } else { today + DAY }
}

fn when(now: u64, target: u64) -> String {
    let day = if now / DAY == target / DAY {
        "Today"
    } else {
        "Tomorrow"
    };
    format!("{day} {}", time_of_day(target))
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
        return Some((format!("Until {} · {} min left", when(now, target), target - now), None, true));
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
pub(super) fn choices(ui: &mut egui::Ui, feed: &Feed, v: &View) {
    let now = feed.view.minute;
    ui.weak("The island runs flat out, then pauses.");
    let i = v.selected;
    if let Some(person) = feed.data.people.get(i).filter(|p| p.is_active()) {
        let from = feed.view.poses[i].act;
        if ui.button(format!("Until {} does something else", person.name))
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
    for (label, target) in [
        ("An hour", now + 60),
        ("Morning", next_clock(now, 6 * 60)),
        ("Evening", next_clock(now, 18 * 60)),
        ("A day", now + DAY),
    ] {
        if ui.button(format!("{label}   ·   {}", when(now, target))).clicked()
            && feed.input.try_send(Cmd::RunUntil(target)).is_ok()
        {
            ui.close();
        }
    }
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
    }
}
