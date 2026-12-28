//! Show the latest three throws on the middle board.

use bevy::prelude::*;
use sim_core::target_range::{Mark, RangeVisit, ring, ring_word};

use crate::Feed;

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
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
