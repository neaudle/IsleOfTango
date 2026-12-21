//! Local camera views of transport incidents already recorded by the simulation.
use super::{Angle, Destination, Feed, Frame, View, news, story_time};
use bevy::prelude::*;
use bevy_egui::egui;
use sim_core::{Event, Payload};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Incident {
    Boat(u64),
    Ferry(u64),
}

fn incident(event: &Event) -> Option<Incident> {
    match event.payload {
        Payload::BoatAssist { incident, .. } => Some(Incident::Boat(incident)),
        Payload::FerryService { .. } if event.kind == "out of service" => {
            Some(Incident::Ferry(event.id))
        }
        Payload::FerryService { .. } => event.parents.first().copied().map(Incident::Ferry),
        _ => None,
    }
}

fn rider_event(event: &Event) -> bool {
    matches!(
        event.kind.as_str(),
        "changed plans" | "turned back" | "went around"
    )
}

pub(super) fn site(event: &Event) -> Option<usize> {
    incident(event)?;
    Some(match event.payload {
        Payload::FerryService { ferry, .. } if !rider_event(event) => ferry,
        Payload::BoatAssist { water, .. } if event.kind != "home" => water,
        _ => event.room,
    })
}

fn berth(feed: &Feed, event: &Event, room: usize) -> Option<Vec3> {
    match event.payload {
        Payload::FerryService { ferry, .. } if ferry == room && !rider_event(event) => {
            Some(crate::ferry::berth(&feed.data, &feed.fleet.piers, room))
        }
        _ => None,
    }
}

pub(super) fn focus(view: &mut View, feed: &Feed, event: &Event, angle: Angle) {
    if site(event).is_none() {
        return;
    }
    view.atlas = false;
    if let Angle::Then(room) = angle
        && let Some(at) = berth(feed, event, room)
    {
        crate::panel::focus(view, at, view.zoom);
    }
}

pub(super) fn destination(event: &Event, angle: Angle) -> Option<Destination> {
    site(event)?;
    match angle {
        Angle::Then(room) => Some(Destination::Room(room, 40.)),
        Angle::Now(_) => None,
    }
}

pub(super) fn marker(
    ctx: &egui::Context,
    camera: (&Camera, &GlobalTransform),
    feed: &Feed,
    event: &Event,
    angle: Angle,
) {
    if site(event).is_none() {
        return;
    }
    let at = match angle {
        Angle::Then(room) => {
            let Some(place) = feed.data.rooms.get(room) else {
                return;
            };
            berth(feed, event, room).unwrap_or_else(|| crate::center(place))
        }
        Angle::Now(who) => {
            let angles = news::angles(&feed.data, &feed.view, event);
            if !angles.live || angles.now != Some(who) {
                return;
            }
            crate::location(feed, who) + Vec3::Y
        }
    };
    let Ok(point) = camera.0.world_to_viewport(camera.1, at) else {
        return;
    };
    let point = egui::pos2(point.x, point.y);
    if !ctx.content_rect().contains(point) {
        return;
    }
    let label = match (&event.payload, angle) {
        (Payload::BoatAssist { .. }, Angle::Now(_)) => "Boat assist now",
        (Payload::BoatAssist { .. }, _) => "Recorded boat assist",
        (_, _) if event.kind == "restored" => "Recorded ferry restoration",
        (_, _) => "Recorded ferry interruption",
    };
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("transport-incident"),
    ));
    let color = egui::Color32::from_rgb(255, 208, 114);
    painter.circle_stroke(point, 9., egui::Stroke::new(4.0_f32, egui::Color32::BLACK));
    painter.circle_stroke(point, 9., egui::Stroke::new(2.0_f32, color));
    let text = painter.layout_no_wrap(label.into(), egui::FontId::proportional(14.), color);
    let text_at = point + egui::vec2(-text.size().x / 2., -16. - text.size().y);
    painter.rect_filled(
        egui::Rect::from_min_size(text_at, text.size()).expand(4.),
        4.,
        egui::Color32::from_black_alpha(220),
    );
    painter.galley(text_at, text, color);
}

pub(super) fn history<'a>(
    ui: &mut egui::Ui,
    data: &sim_core::Content,
    frame: &'a Frame,
    selected: &Event,
) -> Option<(&'a Event, Angle)> {
    let incident_id = incident(selected)?;
    let mut picked = None;
    ui.collapsing("Trip and service history", |ui| {
        for event in frame.events.iter().rev().filter(|event| {
            incident(event) == Some(incident_id)
                || matches!(incident_id, Incident::Boat(root) if root == event.id)
        }) {
            ui.label(format!(
                "{} · {}",
                story_time(event.time, frame.minute),
                news::sentence(data, event, &frame.vessels)
            ));
            if event.id != selected.id
                && let Some(room) = site(event)
                && let Some(place) = data.rooms.get(room)
                && ui.small_button(format!("Show {}", place.name)).clicked()
            {
                picked = Some((event, Angle::Then(room)));
            }
        }
    });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_transport_locations_distinguish_service_riders_and_recovery() {
        let mut event = Event {
            actor: 0,
            peer: None,
            room: 2,
            time: 400,
            id: 15,
            parents: vec![],
            links: vec![],
            system: "ferry".into(),
            kind: "departed".into(),
            outcome: sim_core::Outcome::Fine,
            detail: String::new(),
            payload: Payload::FerryService {
                ferry: 3,
                part: None,
            },
        };
        assert_eq!(site(&event), None);
        event.kind = "out of service".into();
        assert_eq!(site(&event), Some(3));
        let outage = incident(&event);
        event.parents = vec![event.id];
        event.id += 1;
        event.kind = "went around".into();
        assert_eq!(incident(&event), outage);
        assert_eq!(site(&event), Some(2));
        event.kind = "restored".into();
        assert_eq!(incident(&event), outage);
        assert_eq!(site(&event), Some(3));

        event.payload = Payload::BoatAssist {
            incident: 17,
            boat: 1,
            occupant: 0,
            water: 4,
            craft: None,
            helper: None,
        };
        event.kind = "waiting".into();
        assert_eq!(site(&event), Some(4));
        event.kind = "home".into();
        assert_eq!(site(&event), Some(2));
    }
}
