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

pub(super) fn menu(ui: &mut egui::Ui, feed: &Feed, v: &mut View, watch: &mut observer::Watch) {
    let now = feed.view.minute;
    if let Some(target) = feed.view.stop_at {
        ui.colored_label(
            GOLD,
            format!("Until {} · {} min left", when(now, target), target - now),
        )
        .on_hover_text("Pause or choose a speed to cancel");
        return;
    }
    if let Some(goal) = feed.view.activity_watch {
        let i = goal.resident;
        let person = &feed.data.people[i];
        let current = feed.view.poses[i].act;
        let running = feed.view.speed != 0;
        let status = if !person.is_active() {
            "No longer active".to_owned()
        } else {
            watch_status(
                goal.from,
                current,
                running.then_some(goal.deadline.saturating_sub(now)),
            )
        };
        if person.is_active() {
            if ui
                .link(&person.name)
                .on_hover_text("Follow this resident")
                .clicked()
            {
                navigation::go(
                    v,
                    feed,
                    watch,
                    navigation::Destination::Follow(i, None),
                    navigation::Source::WatchActivity,
                );
            }
        } else {
            ui.label(&person.name);
        }
        ui.colored_label(if running { GOLD } else { MINT }, status);
        if running {
            return;
        }
    }
    let menu = ui.menu_button(icons::pad("Skip ahead"), |ui| {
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
        let start = |ui: &mut egui::Ui, target| {
            if feed.input.try_send(Cmd::RunUntil(target)).is_ok() {
                ui.close();
            }
        };
        for (label, target) in [
            ("An hour", now + 60),
            ("Morning", next_clock(now, 6 * 60)),
            ("Evening", next_clock(now, 18 * 60)),
            ("A day", now + DAY),
        ] {
            if ui
                .button(format!("{label}   ·   {}", when(now, target)))
                .clicked()
            {
                start(ui, target);
            }
        }
    })
    .response;
    icons::mark(ui, &menu, Icon::Skip, false, None);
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
