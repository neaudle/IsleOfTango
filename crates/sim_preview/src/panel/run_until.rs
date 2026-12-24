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

fn watch_status(goal: ActivityGoal, current: Act, remaining: Option<u64>) -> String {
    let label = match goal {
        ActivityGoal::ChangeFrom(from) => activity(from).to_owned(),
        ActivityGoal::Start(target) | ActivityGoal::LeaveThenReturn(target) => {
            format!("Next · {}", activity(target))
        }
    };
    if let Some(minutes) = remaining {
        return format!("{label} · up to {minutes} min left");
    }
    match goal {
        ActivityGoal::ChangeFrom(from) if current != from => {
            format!("{label} → {}", activity(current))
        }
        ActivityGoal::Start(target) if current == target => {
            format!("Started · {}", activity(target))
        }
        ActivityGoal::ChangeFrom(_) => format!("{label} · one day reached"),
        ActivityGoal::Start(target) | ActivityGoal::LeaveThenReturn(target) => {
            format!("{} · no new start in one day", activity(target))
        }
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
                goal.goal,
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
    ui.menu_button("Skip ahead", |ui| {
        ui.weak("The island runs flat out, then pauses.");
        let i = v.selected;
        if let Some(person) = feed.data.people.get(i).filter(|p| p.is_active()) {
            let from = feed.view.poses[i].act;
            let start_watch = |ui: &mut egui::Ui, goal| {
                let watch = ActivityWatch { resident: i, goal, deadline: now + DAY };
                if feed.input.try_send(Cmd::WatchActivity(watch)).is_ok() {
                    ui.close();
                }
            };
            if ui.button(format!("Until {} does something else", person.name))
                .on_hover_text(format!("{} now. Gives up after one day.", activity(from)))
                .clicked()
            {
                start_watch(ui, ActivityGoal::ChangeFrom(from));
            }
            ui.separator();
        }
        let start = |ui: &mut egui::Ui, target| {
            if feed.input.try_send(Cmd::RunUntil(target)).is_ok() {
                ui.close();
            }
        };
        for (label, minutes) in [
            ("+15 min", 15),
            ("+1 hour", 60),
            ("+6 hours", 360),
            ("+1 day", DAY),
        ] {
            let target = now + minutes;
            if ui
                .button(format!("{label}   ·   {}", when(now, target)))
                .clicked()
            {
                start(ui, target);
            }
        }
        ui.separator();
        for (label, clock) in [("Morning", 6 * 60), ("Noon", 12 * 60), ("Evening", 18 * 60)] {
            let target = next_clock(now, clock);
            if ui
                .button(format!("{label}   ·   {}", when(now, target)))
                .clicked()
            {
                start(ui, target);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuing_an_activity_at_timeout_does_not_count_as_a_new_start() {
        let goal = ActivityGoal::next(Act::Sleep, Act::Sleep);
        assert_eq!(
            watch_status(goal, Act::Sleep, None),
            "Sleeping · no new start in one day"
        );
        assert_eq!(
            watch_status(ActivityGoal::Start(Act::Sleep), Act::Sleep, None),
            "Started · Sleeping"
        );
    }

    #[test]
    fn clock_targets_are_strictly_in_the_future() {
        assert_eq!(next_clock(DAY + 359, 360), DAY + 360);
        assert_eq!(next_clock(DAY + 360, 360), 2 * DAY + 360);
        assert_eq!(next_clock(DAY - 1, 0), DAY);
        assert_eq!(when(DAY - 1, DAY), "Tomorrow 00:00");
    }
}
