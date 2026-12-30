// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The clock while time is let go by (`crate::waiting`), and how far there is
//! still to go.

use super::*;
use crate::waiting::{hhmm, span};

pub(super) fn passing(ctx: &egui::Context, play: &Play) {
    let Some(going) = play.wait.going.filter(|_| play.panel == Panel::None && !play.paused) else { return };
    let (s, now) = (super::osd::scale(ctx), play.game.clock);
    let view = ctx.content_rect();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("passing")));
    let top = Pos2::new(view.center().x, view.top() + 28.0 * s);
    let line = |y: f32, size: f32, text: &str| {
        let wide = p.layout_no_wrap(text.to_owned(), mono(size * s), GLOW).size().x;
        super::osd::letter(&p, top + V2::new(-wide * 0.5, y * s), size, s, text, GLOW);
    };
    line(44.0, 40.0, &hhmm(now));
    let Some(until) = going.until else { return };
    let share = ((now - going.from) / (until - going.from).max(1.0)).clamp(0.0, 1.0) as f32;
    let bar = Rect::from_min_size(top + V2::new(-110.0, 52.0) * s, V2::new(220.0, 5.0) * s);
    p.rect_filled(bar.expand(1.5 * s), 1.0, Color32::from_black_alpha(190));
    p.rect_filled(Rect::from_min_size(bar.min, V2::new(bar.width() * share, bar.height())), 0.0, GLOW);
    let what = going.why.map_or_else(String::new, |what| format!("  {what}"));
    line(80.0, 15.0, &format!("{}{what}  in {}", hhmm(until), span(until - now)));
}
