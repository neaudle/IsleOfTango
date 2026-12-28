//! The target range as someone watching sees it
//! (`sim_core::target_range`).
//!
//! [`section`] is the card on the resident's panel. [`build`] and
//! [`update`] show where the latest three throws landed on the middle
//! board in the world.

use bevy::prelude::*;
use bevy_egui::egui;
use sim_core::target_range::{BOARD, BULL, Mark, RED, RangeVisit, ring, ring_word, turn_words};

use crate::Feed;

const WOOD: egui::Color32 = egui::Color32::from_rgb(74, 48, 33);
const CREAM: egui::Color32 = egui::Color32::from_rgb(245, 227, 184);
const REDC: egui::Color32 = egui::Color32::from_rgb(184, 41, 36);

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// Draws the board with the throws that have landed on it.
fn board(ui: &mut egui::Ui, marks: &[Mark]) {
    let size = 120.;
    // The picture shows a little past the board's edge, where wide ones go.
    let (half_w, half_h) = (110., 96.);
    let k = size / (2. * half_w);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, 2. * half_h * k), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let c = rect.center();
    let at = |x: f32, y: f32| egui::pos2(c.x + x * k, c.y - y * k);
    let square = |hx: i32, hy: i32| {
        egui::Rect::from_center_size(c, egui::vec2(2. * hx as f32 * k, 2. * hy as f32 * k))
    };
    p.rect_filled(rect, 4., WOOD);
    p.rect_filled(square(BOARD.0, BOARD.1), 2., CREAM);
    p.rect_filled(square(RED, RED), 1., REDC);
    p.rect_filled(square(BULL, BULL), 1., CREAM);
    for &(x, y) in marks {
        let x = f32::from(x).clamp(-half_w + 4., half_w - 4.);
        let y = f32::from(y).clamp(-half_h + 4., half_h - 4.);
        p.circle_filled(at(x, y), (4.5 * k).max(3.), egui::Color32::from_rgb(28, 40, 52));
        p.circle_stroke(
            at(x, y),
            (4.5 * k).max(3.),
            egui::Stroke::new(1_f32, egui::Color32::WHITE),
        );
    }
}

/// "steady", by how widely the throws scatter.
fn arm_words(spread: f32) -> &'static str {
    if spread < 24. {
        "a steady aim"
    } else if spread < 31. {
        "a fair aim"
    } else if spread < 38. {
        "an unpractised aim"
    } else {
        "a wild aim"
    }
}

fn log_line(n: &str, log: &sim_core::target_range::RangeLog) -> Option<String> {
    if log.games == 0 {
        return None;
    }
    let rounds = match log.games {
        1 => "one round".to_string(),
        k => format!("{k} rounds"),
    };
    let mut s = format!(
        "{n} has played {rounds} at the range and won {}. Best score: {} of 27.",
        log.wins, log.best
    );
    match log.cleared {
        0 => {}
        1 => s.push_str(" Once put all three in the bull."),
        k => s.push_str(&format!(" Put all three in the bull {k} times.")),
    }
    Some(s)
}

/// The target range card on a resident's panel.
pub fn section(ui: &mut egui::Ui, feed: &Feed, i: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let v = &f.range;
    let n = first(d.people[i].name.as_str());
    let game = f
        .range_visit
        .filter(|g| g.result.is_none() && g.players.contains(&Some(i)));
    let Some(g) = game else {
        // Not at the targets: a line for those who have been.
        if let Some(line) = log_line(n, &v.log) {
            ui.strong("Target range");
            ui.weak(line);
            ui.separator();
        }
        return;
    };
    ui.strong("At the target range");
    let slot = usize::from(g.players[1] == Some(i));
    let other = g.players[1 - slot];
    match other {
        None => {
            ui.label(format!("{n} has signed up and is waiting for someone to play."));
        }
        Some(o) => {
            let on = first(d.people[o].name.as_str());
            ui.label(format!(
                "{n} {} – {} {on}, {} of 6 turns shot.",
                g.scores[slot],
                g.scores[1 - slot],
                g.turns
            ));
        }
    }
    if let Some((marks, by)) = g.marks {
        let whose = g.players[usize::from(by)].map_or("", |p| first(d.people[p].name.as_str()));
        ui.horizontal(|ui| {
            board(ui, &marks);
            let total: u8 = marks.iter().map(|&m| ring(m)).sum();
            ui.label(format!(
                "{whose}'s last three: {}. {total} for the turn.",
                turn_words(marks)
            ));
        });
    }
    ui.weak(format!(
        "{n} has {}{}. The bull scores 3, the red 2, the outer 1.",
        arm_words(v.spread),
        if v.wind_kmh >= 25 {
            format!(", and the wind is {} km/h across the range", v.wind_kmh)
        } else {
            String::new()
        }
    ));
    if let Some(line) = log_line(n, &v.log) {
        ui.weak(line);
    }
    ui.separator();
}

/// What the latest turn was, for the label over the range.
pub fn last_turn(names: [&str; 2], g: &RangeVisit) -> Option<String> {
    let (marks, by) = g.marks?;
    let who = first(names[usize::from(by).min(1)]);
    Some(match marks.map(ring) {
        [3, 3, 3] => format!("{who}: three in the bull!"),
        [0, 0, 0] => format!("{who}: all three wide"),
        rings => format!(
            "{who}: {}",
            rings.map(|r| ring_word(r).trim_start_matches("the ")).join(", ")
        ),
    })
}

/// One of the three throws stuck in the middle board.
#[derive(Component)]
pub struct Stuck(usize);

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    if !feed.data.rooms.iter().any(|r| r.key == sim_core::target_range::VENUE) {
        return;
    }
    let mesh = meshes.add(Sphere::new(0.06));
    let colours = [
        Color::srgb(0.13, 0.32, 0.55),
        Color::srgb(0.95, 0.72, 0.2),
        Color::srgb(0.16, 0.5, 0.3),
    ];
    for (n, colour) in colours.into_iter().enumerate() {
        commands.spawn((
            Stuck(n),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(materials.add(colour)),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

/// Where a throw that landed at `mark` sits in the world: on the face of
/// the middle board, or in the grass under the wall when it went wide.
pub fn stuck_at(range: Vec3, mark: Mark) -> Vec3 {
    let (x, y) = (f32::from(mark.0) / 100., f32::from(mark.1) / 100.);
    if ring(mark) == 0 {
        range + Vec3::new(x, 0.06, 5.2)
    } else {
        range + Vec3::new(x, 1.48 + y, 5.5)
    }
}

pub fn update(feed: Res<Feed>, mut stuck: Query<(&Stuck, &mut Transform, &mut Visibility)>) {
    let marks = feed.view.range_visit.and_then(|g| Some((g.room, g.marks?.0)));
    for (s, mut transform, mut visibility) in &mut stuck {
        match marks {
            Some((room, marks)) => {
                let range = crate::target_range::point(&feed.data, room);
                transform.translation = stuck_at(range, marks[s.0]);
                *visibility = Visibility::Visible;
            }
            None => *visibility = Visibility::Hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stuck_marks_sit_on_the_board_or_in_the_grass() {
        let range = Vec3::new(10., 0., 20.);
        assert_eq!(stuck_at(range, (0, 0)), Vec3::new(10., 1.48, 25.5));
        assert!(stuck_at(range, (120, 0)).y < 0.1);
    }

    #[test]
    fn label() {
        let names = ["Cam Day", "Bex Brant"];
        let mut g: RangeVisit = serde_json::from_value(serde_json::json!({
            "room": 0, "players": [0, 1], "spectator": null, "scores": [0, 0], "turns": 1,
            "deadline": 9, "result": null, "started": [0, 0], "spectator_start": 0, "event": 0
        }))
        .unwrap();
        assert_eq!(last_turn(names, &g), None);
        g.marks = Some(([(0, 0), (30, 0), (120, 0)], 1));
        assert_eq!(last_turn(names, &g).unwrap(), "Bex: bull, red, wide");
        g.marks = Some(([(0, 0); 3], 0));
        assert_eq!(last_turn(names, &g).unwrap(), "Cam: three in the bull!");
    }
}
