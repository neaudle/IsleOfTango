use super::*;

#[derive(Default)]
pub(super) struct Labels(pub(super) Vec<egui::Rect>);

impl Labels {
    /// Keep short captions on one line. Long destinations wrap above the
    /// head and slide inward near the viewport edge or the reading dock.
    pub(super) fn resident(&mut self, painter: &egui::Painter, at: Pos2, feed: &Feed, i: usize) {
        let clip = painter.clip_rect().shrink(5.);
        if !clip.contains(at) || clip.width() < 90. {
            return;
        }
        let name = &feed.data.people[i].name;
        let doing = observer::news::doing(&feed.data, &feed.view, i);
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = (clip.width() - 16.).min(280.);
        job.halign = egui::Align::Center;
        for (text, color) in [(name.as_str(), GOLD), (" ", GOLD), (&doing, C::WHITE)] {
            job.append(text, 0., egui::TextFormat::simple(FontId::proportional(14.), color));
        }
        let galley = painter.layout_job(job);
        let size = galley.size() + egui::vec2(16., 9.);
        if size.x > clip.width() {
            return;
        }
        let x = at.x.clamp(clip.left() + size.x / 2., clip.right() - size.x / 2.);
        for shift in [0., 25., 50.] {
            let bottom = at.y + 7. - shift;
            let badge = egui::Rect::from_center_size(pos2(x, bottom - size.y / 2.), size);
            if clip.contains_rect(badge) && !self.0.iter().any(|r| r.intersects(badge.expand(3.))) {
                self.0.push(badge);
                let tip = at + egui::vec2(0., 12.);
                painter.line_segment([badge.center_bottom(), tip], (1.5, GOLD));
                painter.rect_filled(badge, 6., theme::NIGHT);
                painter.galley(pos2(x, badge.top() + 4.), galley, C::WHITE);
                return;
            }
        }
        self.draw(painter, at, name, GOLD);
    }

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
        painter.rect_filled(badge, 4., theme::PANEL);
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
    atlas: bool,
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
    let mut marks = Vec::new();
    for id in 0..d.settlements.len() {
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
                    C::TRANSPARENT,
                    (1., MINT),
                ));
            }
        }
        if atlas {
            town_mark(painter, at);
        }
        let above = pos2(at.x, region.map_or(at.y, |r| r.top()).min(at.y - 7.) - 13.);
        marks.push((id, at, above));
    }
    // Names after every outline and dot, so none is drawn over.
    for (id, at, above) in marks {
        let name = &d.settlements[id].name;
        // Half a badge and a gap, for a name set beside its dot.
        let aside = name.chars().count() as f32 * 3.6 + 18.;
        let badge = [above, at + egui::vec2(0., 17.), at + egui::vec2(aside, 0.), at - egui::vec2(aside, 0.)]
            .into_iter()
            .take(if atlas { 4 } else { 2 })
            .find_map(|spot| labels.draw(painter, spot, name, MINT));
        if click.is_some_and(|pt| badge.is_some_and(|r| r.contains(pt))) {
            name_hit = Some(id);
        }
    }
    name_hit.or(zone_hit)
}

/// A settlement's dot on the island map.
pub(super) fn town_mark(painter: &egui::Painter, at: Pos2) {
    painter.circle_filled(at, 6.5, C::from_rgb(22, 28, 38));
    painter.circle_filled(at, 4.5, MINT);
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
