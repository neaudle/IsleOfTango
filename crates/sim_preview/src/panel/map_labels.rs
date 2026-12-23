use super::*;

#[derive(Default)]
pub(super) struct Labels(Vec<egui::Rect>);

impl Labels {
    pub(super) fn draw(
        &mut self,
        painter: &egui::Painter,
        at: Pos2,
        text: &str,
        ink: C,
    ) -> Option<egui::Rect> {
        let galley = painter.layout_no_wrap(text.into(), FontId::proportional(13.), ink);
        let text_rect = egui::Rect::from_center_size(at, galley.size());
        let badge = text_rect.expand2(egui::vec2(6., 3.));
        if !painter.clip_rect().contains_rect(badge)
            || self
                .0
                .iter()
                .any(|other| other.intersects(badge.expand(3.)))
        {
            return None;
        }
        self.0.push(badge);
        painter.rect_filled(badge, 4., C::from_rgb(23, 43, 50));
        painter.galley(text_rect.min, galley, ink);
        Some(badge)
    }
}

pub(super) fn settlements(
    painter: &egui::Painter,
    feed: &Feed,
    project: &impl Fn(Vec3) -> Option<Pos2>,
    click: Option<Pos2>,
    labels: &mut Labels,
) -> Option<usize> {
    let d = &feed.data;
    let mut bounds = vec![None::<(Vec2, Vec2)>; d.settlements.len()];
    // Outline the built area using ground-floor building footprints.
    for (id, room) in d.rooms.iter().enumerate() {
        if room.outdoor || room.z != 0. {
            continue;
        }
        let at = center(room);
        let rotation = facing(d, id);
        for (x, z) in [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)] {
            let corner = (at
                + rotation * Vec3::new(x * room.width as f32 / 2., 0., z * room.depth as f32 / 2.))
            .xz();
            let extents = &mut bounds[d.district(id)];
            *extents = Some(extents.map_or((corner, corner), |(min, max)| {
                (min.min(corner), max.max(corner))
            }));
        }
    }
    let mut zone_hit = None;
    let mut name_hit = None;
    for (id, town) in d.settlements.iter().enumerate() {
        let anchor = center(&d.rooms[d.center(id)]);
        let Some(at) = project(anchor) else { continue };
        let mut region = None;
        if let Some((min, max)) = bounds[id] {
            let corners: Vec<_> = [min, Vec2::new(min.x, max.y), max, Vec2::new(max.x, min.y)]
                .into_iter()
                .filter_map(|p| project(Vec3::new(p.x, anchor.y, p.y)))
                .collect();
            if corners.len() == 4 {
                region = Some(egui::Rect::from_points(&corners));
                if click.is_some_and(|pt| inside_zone(&corners, pt)) {
                    zone_hit = Some(id);
                }
                painter.add(egui::Shape::convex_polygon(
                    corners,
                    C::from_rgba_unmultiplied(89, 174, 158, 54),
                    (1., MINT),
                ));
            }
        }
        let badge_at = pos2(at.x, region.map_or(at.y, |r| r.top()) - 13.);
        let badge = labels
            .draw(painter, badge_at, &town.name, MINT)
            .or_else(|| labels.draw(painter, at + egui::vec2(0., 15.), &town.name, MINT));
        if click.is_some_and(|pt| badge.is_some_and(|r| r.contains(pt))) {
            name_hit = Some(id);
        }
    }
    name_hit.or(zone_hit)
}

fn inside_zone(corners: &[Pos2], point: Pos2) -> bool {
    let sides = || {
        corners
            .iter()
            .zip(corners.iter().cycle().skip(1))
            .map(|(&a, &b)| {
                let edge = b - a;
                let offset = point - a;
                edge.x * offset.y - edge.y * offset.x
            })
    };
    sides().all(|side| side >= 0.) || sides().all(|side| side <= 0.)
}

#[test]
fn settlement_zone_click_follows_the_projected_outline() {
    let corners = [pos2(5., 0.), pos2(10., 5.), pos2(5., 10.), pos2(0., 5.)];
    assert!(inside_zone(&corners, pos2(5., 5.)));
    assert!(inside_zone(&corners, pos2(5., 0.)));
    assert!(!inside_zone(&corners, pos2(1., 1.)));
}

pub(super) fn visit(
    v: &mut View,
    feed: &Feed,
    watch: &mut observer::Watch,
    arrivals: Option<&crate::landmark::Arrivals>,
    town: usize,
) {
    navigation::jump(v, watch, |v, _| {
        frame_settlement(v, feed, arrivals, town);
        v.ferry = None;
        v.room = None;
        v.peek = None;
        v.inspect = false;
        v.atlas = false;
    });
}

pub(super) fn outage(
    painter: &egui::Painter,
    feed: &Feed,
    project: impl Fn(Vec3) -> Option<Pos2>,
    click: Option<Pos2>,
    labels: &mut Labels,
) -> Option<usize> {
    let (supply, cold) = feed.view.reach_power.cold_store(false);
    if supply != "unpowered" {
        return None;
    }
    let d = &feed.data;
    let room = d
        .rooms
        .iter()
        .position(|r| r.key == sim_core::power::WORKSHOP)?;
    let town = d.district(room);
    let count = affected_fridges(feed, town).count();
    let status = if cold { "holding cold" } else { "warm" };
    let text = format!(
        "{} outage · {count} fridges {status}",
        d.settlements[town].name
    );
    let at = project(center(&d.rooms[room]) + Vec3::Y * 8.)?;
    let bounds = labels
        .draw(painter, at + egui::vec2(0., 18.), &text, GOLD)
        .or_else(|| labels.draw(painter, at + egui::vec2(0., 40.), &text, GOLD))?;
    click.filter(|pt| bounds.contains(*pt)).map(|_| room)
}

pub(super) fn affected_fridges(feed: &Feed, town: usize) -> impl Iterator<Item = usize> + '_ {
    let d = &feed.data;
    feed.view
        .cold_stores
        .iter()
        .enumerate()
        .filter_map(move |(id, stock)| {
            let key = &d.rooms[id].key;
            (stock.is_some() && d.district(id) == town && key != sim_core::power::CAFE)
                .then_some(id)
        })
}
