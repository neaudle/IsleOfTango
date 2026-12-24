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

pub(super) fn menu(ui: &mut egui::Ui, feed: &Feed) {
    let now = feed.view.minute;
    if let Some(target) = feed.view.stop_at {
        ui.colored_label(
            GOLD,
            format!("Until {} · {} min left", when(now, target), target - now),
        )
        .on_hover_text("Pause or choose a speed to cancel");
        return;
    }
    ui.menu_button("Run until", |ui| {
        ui.label("Run at Max and pause automatically");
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
        ui.label("Next occurrence on the island clock");
        let key = egui::Id::new("run_until_clock");
        let (mut hour, mut minute) = ui.data(|d| d.get_temp::<(u64, u64)>(key)).unwrap_or((6, 0));
        ui.add(egui::Slider::new(&mut hour, 0..=23).text("Hour"));
        ui.add(egui::Slider::new(&mut minute, 0..=59).text("Minute"));
        ui.data_mut(|d| d.insert_temp(key, (hour, minute)));
        let target = next_clock(now, hour * 60 + minute);
        if ui
            .button(RichText::new(format!("Run until {}", when(now, target))).color(MINT))
            .clicked()
        {
            start(ui, target);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_targets_are_strictly_in_the_future() {
        assert_eq!(next_clock(DAY + 359, 360), DAY + 360);
        assert_eq!(next_clock(DAY + 360, 360), 2 * DAY + 360);
        assert_eq!(next_clock(DAY - 1, 0), DAY);
        assert_eq!(when(DAY - 1, DAY), "Tomorrow 00:00");
    }
}
