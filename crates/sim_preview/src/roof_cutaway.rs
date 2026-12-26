/// Upper storeys leave in the ground-floor view. The roof cutaway also hides
/// roof-owned pieces such as gables and exterior chimney stacks.
pub(crate) fn roof_hidden(
    upstairs: bool,
    ground_floor_only: bool,
    roof_owned: bool,
    show_roofs: bool,
    cutaway: bool,
) -> bool {
    (upstairs && ground_floor_only) || (roof_owned && (!show_roofs || cutaway))
}

/// In room coordinates, the front wall is at positive Z. Keep the cutaway
/// open over the canopy and a short approach so the doorway stays in view.
pub(crate) fn at_covered_entrance(
    [x, z]: [f32; 2],
    [half_width, front]: [f32; 2],
    door_x: f32,
    [porch_width, porch_depth]: [f32; 2],
) -> bool {
    (x.abs() <= half_width && z.abs() <= front)
        || ((x - door_x).abs() <= porch_width / 2.
            && (front..=front + porch_depth + 3.).contains(&z))
}

/// The widest view in which a storey built over a yard lifts out of the way.
pub(crate) const YARD_LIFT_SPAN: f32 = 90.;

/// A storey built over open ground (the Loft over the hall yard) hides the
/// busiest place in town. When the lens is close and looking at the ground
/// beneath one, the storey lifts as a cottage roof does, so the people in
/// the yard can be watched without selecting anything.
pub(crate) fn over_yard(d: &sim_core::Content, aim: bevy::math::Vec3, span: f32) -> bool {
    if span > YARD_LIFT_SPAN {
        return false;
    }
    d.rooms.iter().enumerate().any(|(j, upper)| {
        if upper.z <= 0. || upper.outdoor {
            return false;
        }
        let local = crate::scene::facing(d, j).inverse() * (aim - crate::scene::center(upper));
        // The whole yard below counts, not only the part under the storey:
        // from the usual angle the storey stands in front of the rest too.
        d.rooms.iter().any(|yard| {
            yard.outdoor
                && yard.z <= 0.
                && yard.town == upper.town
                && yard.building == upper.building
                && local.x.abs() <= yard.width.max(upper.width) as f32 / 2. + 2.
                && local.z.abs() <= yard.depth.max(upper.depth) as f32 / 2. + 2.
        })
    })
}

pub(crate) fn same_building(d: &sim_core::Content, cutaway: Option<usize>, room: usize) -> bool {
    let part = &d.rooms[room];
    !part.outdoor
        && part.building != "outside"
        && cutaway
            .and_then(|id| d.rooms.get(id))
            .is_some_and(|target| {
                !target.outdoor && target.town == part.town && target.building == part.building
            })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Vec3;

    #[test]
    fn the_loft_lifts_off_the_hall_yard_when_watched_closely() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        let yard = d.rooms.iter().find(|r| r.key == sim_core::HALL_YARD).unwrap();
        let at = crate::scene::center(yard).with_y(0.);
        assert!(over_yard(d, at, 30.));
        assert!(over_yard(d, at + Vec3::new(10., 0., 15.), 60.));
        // From far off the building stands whole, and so does everything
        // away from the yard.
        assert!(!over_yard(d, at, 200.));
        assert!(!over_yard(d, at + Vec3::new(80., 0., 0.), 30.));
        let home = d.rooms.iter().find(|r| r.key == "reach-west").unwrap();
        assert!(!over_yard(d, crate::scene::center(home), 20.));
    }
}
