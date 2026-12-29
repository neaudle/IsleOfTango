// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keep notices away from faces, including when someone bends down to the rack.

use super::*;

#[derive(Default)]
pub(super) struct Placement {
    text: String,
    corner: Option<Align2>,
}

impl Placement {
    fn choose(&mut self, screen: Rect, size: V2, faces: &[Rect], cinema: bool, right_busy: bool) -> Align2 {
        let clearance = |anchor: Align2| {
            let plate = anchor.align_size_within_rect(size, screen);
            faces.iter().map(|face| {
                let gap = (plate.min - face.max).max(face.min - plate.max);
                gap.x.max(gap.y)
            }).fold(f32::INFINITY, f32::min)
        };
        // Stay put as the recipient walks away. Only move again if another
        // face enters the same corner or a panel takes that space.
        let available = |a| !(cinema && a == Align2::LEFT_TOP || right_busy && a == Align2::RIGHT_TOP);
        let center = Align2::CENTER_TOP;
        let anchor = if let Some(a) = self.corner.filter(|&a| available(a) && clearance(a) > 8.0) {
            a
        } else if clearance(center) > 8.0 {
            center
        } else {
            // Give a resident room to turn and leave on the same side.
            [center, Align2::LEFT_TOP, Align2::RIGHT_TOP].into_iter()
                .filter(|&a| available(a))
                .max_by(|&a, &b| clearance(a).total_cmp(&clearance(b)))
                .unwrap_or(center)
        };
        self.corner = Some(anchor);
        anchor
    }

    pub(super) fn show(&mut self, ctx: &egui::Context, text: &str, left: f32, faces: impl Iterator<Item = Rect>, cinema: bool, right_busy: bool) {
        if self.text != text {
            self.text = text.to_owned();
            self.corner = None;
        }
        let screen = ctx.content_rect().shrink(18.0);
        let width = (screen.width() * 0.38).clamp(220.0, 420.0);
        let font = mono(17.0);
        let size = ctx.fonts_mut(|f| f.layout(text.to_owned(), font.clone(), GLOW, width).size()) + V2::splat(28.0);
        let anchor = self.choose(screen, size, &faces.collect::<Vec<_>>(), cinema, right_busy);
        let offset = match anchor {
            Align2::LEFT_TOP => 18.0,
            Align2::RIGHT_TOP => -18.0,
            _ => 0.0,
        };
        let fade = (left / 0.6).clamp(0.0, 1.0);
        egui::Area::new(egui::Id::new("banner")).order(egui::Order::Foreground).interactable(false).anchor(anchor, [offset, 18.0]).show(ctx, |ui| {
            case().multiply_with_opacity(fade).show(ui, |ui| {
                ui.set_max_width(width);
                ui.label(RichText::new(text).font(font).color(GLOW.gamma_multiply(fade)));
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_leaves_room_for_the_turn_and_stays_put() {
        let mut notice = Placement::default();
        let screen = Rect::from_min_size(Pos2::ZERO, V2::new(1400.0, 860.0));
        let size = V2::new(396.0, 48.0);
        let head = |x| Rect::from_center_size(Pos2::new(x, 90.0), V2::splat(320.0));
        for x in [610.0, 360.0, 140.0] {
            assert_eq!(notice.choose(screen, size, &[head(x)], false, false), Align2::RIGHT_TOP);
        }
        assert_eq!(notice.choose(screen, size, &[], false, false), Align2::RIGHT_TOP);
        // Opening the minimap frees the right corner for the chart.
        assert_eq!(notice.choose(screen, size, &[head(610.0)], false, true), Align2::LEFT_TOP);
        assert_eq!(notice.choose(screen, size, &[head(780.0)], true, false), Align2::RIGHT_TOP);
    }
}
