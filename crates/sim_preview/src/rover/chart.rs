//! A fixed north-up street plan. Fit the current leg, or the whole round on M.
use super::*;
use crate::theme::*;
use egui::{Align2, FontId, Pos2, Rect, Stroke, pos2, vec2};

struct Chart {
    origin: Vec2,
    frame: Rect,
    scale: f32,
}

impl Chart {
    fn fit(frame: Rect, bot: Vec3, goal: Vec3) -> Self {
        let span = (goal - bot).xz().abs().max_element().max(48.);
        Self {
            origin: (goal + bot).xz() * 0.5,
            frame,
            scale: (frame.width() - 38.) / span,
        }
    }

    fn point(&self, v: Vec3) -> Pos2 {
        let d = (v.xz() - self.origin) * self.scale;
        self.frame.center() + vec2(d.x, d.y)
    }

    // Sample the same water cutoff as Rover::clear once for the port.
    fn shore(&self, p: &egui::Painter, feed: &Feed, depot: Vec3) {
        let id = egui::Id::new(("bot coast", feed.seed));
        let tex = p
            .ctx()
            .data(|d| d.get_temp::<egui::TextureHandle>(id))
            .unwrap_or_else(|| {
                let mut img = egui::ColorImage::filled([128, 128], RAISED);
                for y in 0..128 {
                    for x in 0..128 {
                        let here = depot + Vec3::new(x as f32 - 63.5, 0., y as f32 - 63.5) * 8.;
                        if ground(feed, here).y <= water::LEVEL + 0.1 {
                            img[(x, y)] = egui::Color32::from_rgb(27, 66, 88);
                        }
                    }
                }
                let tex = p
                    .ctx()
                    .load_texture("port", img, egui::TextureOptions::LINEAR);
                p.ctx().data_mut(|d| d.insert_temp(id, tex.clone()));
                tex
            });
        p.image(
            tex.id(),
            Rect::from_center_size(self.point(depot), vec2(1024., 1024.) * self.scale),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            egui::Color32::WHITE,
        );
    }
}

impl Rover {
    pub(super) fn chart(&self, painter: &egui::Painter, feed: &Feed, area: Rect) -> Rect {
        let side = if self.overview {
            (area.height() - 30.).min(area.width()).min(540.)
        } else {
            (area.width() * 0.30)
                .clamp(154., 248.)
                .min(area.height() - 30.)
                .min(area.width())
        };
        if side < 110. {
            return Rect::NOTHING;
        }
        let card = if self.overview {
            Align2::CENTER_CENTER.anchor_size(area.center(), vec2(side, side + 30.))
        } else {
            Align2::LEFT_TOP.anchor_size(area.left_top(), vec2(side, side + 30.))
        };
        painter.rect_filled(card, 6., NIGHT);
        let frame = Rect::from_min_size(card.min, vec2(side, side)).shrink(3.);
        let p = painter.with_clip_rect(frame);
        let stops = &feed.view.salt_stops;
        let depot = self.depot_pad;
        let rescue = self.rescue(feed);
        let goal = rescue.map_or_else(|| self.target(feed), |(_, at)| at);
        let mut lo = self.pos.min(goal);
        let mut hi = self.pos.max(goal);
        if self.overview {
            lo = lo.min(depot);
            hi = hi.max(depot);
            for s in stops {
                let at = dock(feed, s.station);
                lo = lo.min(at);
                hi = hi.max(at);
            }
            for who in self.diners(feed) {
                let at = self.meet(feed, who);
                lo = lo.min(at);
                hi = hi.max(at);
            }
        }
        let map = Chart::fit(frame, lo, hi);
        p.rect_filled(frame, 0., RAISED);
        map.shore(&p, feed, depot);
        for street in feed.data.streets() {
            let a = map.point(scene::world(street.a));
            let b = map.point(scene::world(street.b));
            if frame.intersects(Rect::from_two_pos(a, b).expand(5.)) {
                let width = if street.road { 5. } else { 2. };
                p.line_segment(
                    [a, b],
                    Stroke::new(
                        (width * map.scale).clamp(1.5, 12.),
                        if street.road { FADED } else { PRESSED },
                    ),
                );
            }
        }
        // A way over open ground that the wheels will hold, when the
        // errand is a part no road goes to.
        let way = if rescue.is_none() { self.find_way(feed) } else { &[] };
        for dash in way.windows(2).step_by(2) {
            let (a, b) = (map.point(dash[0]), map.point(dash[1]));
            if frame.contains(a) || frame.contains(b) {
                p.line_segment([a, b], Stroke::new(2_f32, LAMP));
            }
        }
        for wall in &self.walls {
            let h = wall.half;
            if !frame
                .expand(h.length() * map.scale)
                .contains(map.point(wall.centre))
            {
                continue;
            }
            let rot = Quat::from_rotation_y(wall.yaw);
            let corners = [(-h.x, -h.y), (h.x, -h.y), (h.x, h.y), (-h.x, h.y)]
                .map(|(x, z)| map.point(wall.centre + rot * Vec3::new(x, 0., z)));
            p.add(egui::Shape::convex_polygon(
                corners.to_vec(),
                PRESSED,
                Stroke::new(1_f32, NIGHT),
            ));
        }
        let bot = map.point(self.pos);
        let target = map.point(goal);
        let mut used = vec![
            Rect::from_center_size(bot, vec2(26., 26.)),
            Rect::from_center_size(target, vec2(20., 20.)),
        ];
        let mut mark = |at: Pos2, name: &str, active: bool| {
            if !frame.shrink(4.).contains(at) {
                return;
            }
            let ink = if active { LAMP } else { BRIGHT };
            if !active && at.distance(target) > 12. {
                p.circle(at, 4., NIGHT, Stroke::new(2_f32, ink));
            }
            let text = p.layout_no_wrap(name.into(), FontId::proportional(13.), ink);
            let size = text.size() + vec2(8., 4.);
            if size.x > frame.width() {
                return;
            }
            for sign in [1., -1.] {
                let x =
                    at.x.clamp(frame.left() + size.x / 2., frame.right() - size.x / 2.);
                let rect = Rect::from_center_size(pos2(x, at.y + sign * (size.y / 2. + 15.)), size);
                if frame.contains_rect(rect) && !used.iter().any(|r| r.intersects(rect)) {
                    used.push(rect);
                    p.rect_filled(rect, 4., NIGHT);
                    p.galley(rect.min + vec2(4., 2.), text, ink);
                    break;
                }
            }
        };
        let shop = |i: usize| feed.data.rooms[stops[i].station].name.as_str();
        let loaded = feed.view.rover_loaded;
        let dropped = self.spill.is_some();
        let plate = self.plate_label(feed).filter(|_| !dropped);
        mark(
            target,
            if let Some((bot, _)) = rescue {
                &bot.name
            } else if dropped {
                "Bag"
            } else if let Some(name) = &plate {
                name
            } else if loaded {
                shop(self.stop)
            } else {
                "Depot"
            },
            true,
        );
        if loaded || dropped || plate.is_some() {
            mark(map.point(depot), "Depot", false);
        }
        // Everyone who has missed a meal, wherever they have got to.
        for who in self.diners(feed) {
            let at = map.point(self.meet(feed, who));
            if at.distance(target) > 12. {
                mark(at, &feed.data.people[who].name, false);
            }
        }
        // Whoever is speaking to the bot, so a voice can be put to a place.
        if let Some((who, _)) = self.caption(feed) {
            let at = map.point(crate::location(feed, who));
            if at.distance(target) > 12. && at.distance(bot) > 12. {
                let name = &feed.data.people[who].name;
                mark(at, name.split(' ').next().unwrap_or(name), false);
            }
        }
        for (i, s) in stops.iter().enumerate() {
            if i != self.stop || !loaded || dropped {
                mark(map.point(dock(feed, s.station)), shop(i), false);
            }
        }
        // Every lead: a bolt, lit where the big socket is open to it.
        for lead in &feed.view.rover_leads {
            let at = map.point(lead::site(feed, lead.place).foot);
            if frame.shrink(6.).contains(at) {
                let ink = if lead.open { LAMP } else { FADED };
                p.circle_filled(at, 7., NIGHT);
                let bolt = [vec2(1.5, -5.5), vec2(-3.5, 0.8), vec2(-0.3, 0.8), vec2(-1.5, 5.5), vec2(3.5, -0.8), vec2(0.3, -0.8)];
                p.add(egui::Shape::closed_line(bolt.iter().map(|&d| at + d).collect(), Stroke::new(1.5_f32, ink)));
            }
        }
        p.circle(target, 9., NIGHT, Stroke::new(3_f32, LAMP));
        let front = vec2(-self.yaw.sin(), -self.yaw.cos());
        let wing = vec2(front.y, -front.x) * 7.;
        p.add(egui::Shape::convex_polygon(
            vec![
                bot + front * 11.,
                bot - front * 7. + wing,
                bot - front * 7. - wing,
            ],
            GLASS,
            Stroke::new(2_f32, NIGHT),
        ));
        let key = if self.overview {
            "M  Close"
        } else {
            "M  All stops"
        };
        painter.text(
            card.left_bottom() + vec2(7., -15.),
            Align2::LEFT_CENTER,
            key,
            FontId::proportional(13.),
            BRIGHT,
        );
        if side >= 150. {
            // A changing scale makes the automatic zoom visible on approach.
            let max = side * 0.29 / map.scale;
            let unit = 10_f32.powf(max.log10().floor());
            let metres = if 5. * unit <= max {
                5. * unit
            } else if 2. * unit <= max {
                2. * unit
            } else {
                unit
            };
            let end = card.right_bottom() - vec2(9., 8.);
            let start = end - vec2(metres * map.scale, 0.);
            painter.line_segment([start, end], Stroke::new(2_f32, GLASS));
            painter.text(
                end - vec2(0., 1.),
                Align2::RIGHT_BOTTOM,
                format!("{metres} m"),
                FontId::proportional(12.),
                GLASS,
            );
        }
        card
    }
}

#[test]
fn fits_both_ends_of_a_run_in_any_direction() {
    let frame = Rect::from_min_size(pos2(20., 90.), vec2(152., 152.));
    for from in [Vec3::ZERO, Vec3::new(20040., 10., 370.)] {
        for delta in [
            Vec3::ZERO,
            Vec3::X,
            Vec3::NEG_Z * 400.,
            Vec3::new(-215., 4., 320.),
        ] {
            let map = Chart::fit(frame, from, from + delta);
            for point in [from, from + delta] {
                assert!(frame.shrink(18.).contains(map.point(point)));
            }
            assert!(map.point(from + Vec3::X).x > map.point(from).x);
            assert!(map.point(from - Vec3::Z).y < map.point(from).y);
        }
    }
}
