//! Crosswind's deck fittings. The catch itself is hauled up and weighed by
//! the people who landed it (`crate::landing`).
use crate::{bridge::Feed, ports::Pier};
use bevy::prelude::*;
use sim_core::geography::ground::CROSSWIND_BERTH_X;

pub(crate) const DECK_HALF: f32 = 2.9;

pub(super) fn cleat_offset() -> f32 {
    -CROSSWIND_BERTH_X as f32 - DECK_HALF + 0.32
}

pub(crate) fn build(commands: &mut Commands, server: &AssetServer, feed: &Feed, pier: Pier) {
    let fittings: Handle<Scene> =
        server.load("models/tango/harbor/crosswind-berth-fittings.glb#Scene0");

    for (serial, _) in feed.data.things.iter().enumerate().filter(|(_, thing)| {
        thing.at == pier.room && feed.data.thing_kinds[thing.kind].key == "work-skiff"
    }) {
        let vessel = serial as u32;
        let Some(slot) = super::work_berth(feed, pier.room, vessel) else {
            continue;
        };
        let edge = Vec3::new(pier.shore.x - DECK_HALF, crate::scene::deck_top(), slot.z);
        commands.spawn((
            SceneRoot(fittings.clone()),
            Transform::from_translation(edge),
        ));
    }
}
