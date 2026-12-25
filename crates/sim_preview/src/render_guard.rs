//! Bevy 0.18 keeps, for every drawn mesh, the tick at which its pipeline was
//! last specialised, and unwraps that entry in three places (main pass,
//! prepass and shadows). The entry is written from a list made in
//! `PostUpdate`; a mesh or material that appears after the list was made but
//! before the frame's visibility check is drawn without one and the renderer
//! panics. Give every drawn mesh an entry before specialisation reads them.
use bevy::pbr::{
    EntitySpecializationTickPair, EntitySpecializationTicks,
    MaterialExtractEntitiesNeedingSpecializationSystems, RenderMaterialInstances,
    late_sweep_material_instances,
};
use bevy::ecs::system::SystemChangeTick;
use bevy::prelude::*;
use bevy::render::{ExtractSchedule, RenderApp};

pub struct RenderGuardPlugin;

impl Plugin for RenderGuardPlugin {
    fn build(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.add_systems(
            ExtractSchedule,
            mend
                .after(MaterialExtractEntitiesNeedingSpecializationSystems)
                .after(late_sweep_material_instances),
        );
    }
}

fn mend(
    instances: Res<RenderMaterialInstances>,
    mut known: ResMut<EntitySpecializationTicks>,
    ticks: SystemChangeTick,
    mut told: Local<bool>,
) {
    let mut mended = 0;
    for &entity in instances.instances.keys() {
        if !known.contains_key(&entity) {
            known.insert(
                entity,
                EntitySpecializationTickPair {
                    system_tick: ticks.this_run(),
                    material_instances_tick: instances.current_change_tick,
                },
            );
            mended += 1;
        }
    }
    if mended > 0 && !*told {
        *told = true;
        warn!("{mended} meshes appeared late in the frame; their pipelines were queued here.");
    }
}
