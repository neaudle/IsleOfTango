//! The look of everything that is not the island itself: bar, dock, popups.
//!
//! Direction: the interface is the island after dark. Surfaces are the indigo
//! of its night sea, writing is the pale parchment of gut-skin rain gear,
//! headings glow like lamp light, and whatever is switched on is painted
//! madder red, the way a seam or a hat band is picked out. A stitched seam
//! of red, bone and harbour blue closes the top bar and the dock edge.
//! Change the palette here, not in the panels.
use bevy_egui::egui::{
    self, Color32 as C, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2,
    Rect, RichText, Stroke, TextStyle, pos2, vec2,
};

/// Night sea: the top bar, badges on the map and the deepest wells.
pub(crate) const NIGHT: C = C::from_rgb(14, 23, 38);
/// The dock, windows, menus and hover cards.
pub(crate) const PANEL: C = C::from_rgb(22, 33, 52);
/// A control at rest, under the pointer and held down.
pub(crate) const RAISED: C = C::from_rgb(37, 52, 77);
pub(crate) const HOVER: C = C::from_rgb(52, 72, 104);
pub(crate) const PRESSED: C = C::from_rgb(66, 90, 126);
/// Hairlines: separators and the rim of a window.
pub(crate) const EDGE: C = C::from_rgb(62, 78, 104);
/// Writing, and writing that matters less.
pub(crate) const PARCHMENT: C = C::from_rgb(234, 224, 200);
pub(crate) const FADED: C = C::from_rgb(170, 168, 156);
pub(crate) const BRIGHT: C = C::from_rgb(252, 246, 230);
/// Lamp light: headlines and the things to notice.
pub(crate) const LAMP: C = C::from_rgb(255, 204, 110);
/// Sea glass: quiet labels, live play, good news.
pub(crate) const GLASS: C = C::from_rgb(134, 214, 196);
/// Harbour blue: plans and routes.
pub(crate) const HARBOUR: C = C::from_rgb(138, 186, 224);
/// Madder red: whatever is switched on or chosen.
pub(crate) const MADDER: C = C::from_rgb(150, 54, 38);
pub(crate) const MADDER_LIT: C = C::from_rgb(196, 82, 58);
/// Trouble, as text on a dark surface.
pub(crate) const TROUBLE: C = C::from_rgb(238, 150, 128);

const SERIF: &str = "island-serif";

/// Fonts and colours for a context. The fonts only exist from the next
/// frame on, so draw nothing with this context in the frame that calls it.
pub(crate) fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        SERIF.into(),
        std::sync::Arc::new(FontData::from_static(include_bytes!("../assets/fonts/DejaVuSerif-Bold.ttf"))),
    );
    let mut serif = vec![SERIF.to_owned()];
    serif.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name(SERIF.into()), serif);
    ctx.set_fonts(fonts);

    ctx.style_mut(|st| {
        st.text_styles.insert(TextStyle::Body, FontId::proportional(13.5));
        st.text_styles.insert(TextStyle::Button, FontId::proportional(13.));
        st.text_styles.insert(TextStyle::Small, FontId::proportional(11.));
        st.spacing.button_padding = vec2(8., 3.);
        st.spacing.item_spacing = vec2(7., 5.);
        st.spacing.window_margin = egui::Margin::same(10);
        let v = &mut st.visuals;
        v.dark_mode = true;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1_f32, EDGE);
        v.window_corner_radius = CornerRadius::same(5);
        v.menu_corner_radius = CornerRadius::same(5);
        v.extreme_bg_color = NIGHT;
        v.faint_bg_color = C::from_rgb(27, 40, 62);
        v.code_bg_color = NIGHT;
        v.hyperlink_color = GLASS;
        v.warn_fg_color = LAMP;
        v.error_fg_color = TROUBLE;
        v.selection.bg_fill = MADDER;
        v.selection.stroke = Stroke::new(1_f32, BRIGHT);
        let r = CornerRadius::same(3);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = PANEL;
        w.noninteractive.weak_bg_fill = PANEL;
        w.noninteractive.bg_stroke = Stroke::new(1_f32, EDGE);
        w.noninteractive.fg_stroke = Stroke::new(1_f32, PARCHMENT);
        w.noninteractive.corner_radius = r;
        for (state, fill, rim, ink) in [
            (&mut w.inactive, RAISED, C::TRANSPARENT, PARCHMENT),
            (&mut w.hovered, HOVER, LAMP.gamma_multiply(0.55), BRIGHT),
            (&mut w.active, PRESSED, LAMP, BRIGHT),
            (&mut w.open, HOVER, EDGE, BRIGHT),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1_f32, rim);
            state.fg_stroke = Stroke::new(1_f32, ink);
            state.corner_radius = r;
            state.expansion = 0.;
        }
    });
}

/// Second half of `apply`, for the frame after it: headings take the serif.
pub(crate) fn settle(ctx: &egui::Context) {
    ctx.style_mut(|st| {
        st.text_styles.insert(TextStyle::Heading, FontId::new(18., FontFamily::Name(SERIF.into())));
    });
}

/// A story's headline: lamp-lit serif, a little smaller than a page title.
pub(crate) fn headline(text: impl Into<String>) -> RichText {
    RichText::new(text).heading().size(15.5).color(LAMP)
}

/// The stitched seam, running from `from` for `length` points.
pub(crate) fn seam(p: &Painter, from: Pos2, length: f32, vertical: bool) {
    const STITCH: f32 = 9.;
    const GAP: f32 = 5.;
    let thread = [MADDER_LIT, PARCHMENT.gamma_multiply(0.62), C::from_rgb(95, 132, 162)];
    let along = |d: f32| if vertical { vec2(0., d) } else { vec2(d, 0.) };
    let across = if vertical { vec2(2., 0.) } else { vec2(0., 2.) };
    p.rect_filled(Rect::from_min_size(from, along(length) + across), 0., C::from_rgb(8, 13, 22));
    let mut at = GAP;
    let mut n = 0;
    while at + STITCH <= length {
        let min = from + along(at);
        p.rect_filled(Rect::from_min_size(min, along(STITCH) + across), 1., thread[n % 3]);
        at += STITCH + GAP;
        n += 1;
    }
}

/// The seam along the bottom edge of a panel that hangs from the top.
pub(crate) fn seam_under(ctx: &egui::Context, panel: Rect) {
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("bar seam")));
    seam(&p, pos2(panel.left(), panel.bottom() - 2.), panel.width(), false);
}

/// The seam down the island-facing edge of the dock.
pub(crate) fn seam_beside(ctx: &egui::Context, panel: Rect) {
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("dock seam")));
    seam(&p, panel.left_top(), panel.height(), true);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast of text on a surface.
    fn contrast(a: C, b: C) -> f32 {
        let lum = |c: C| {
            let f = |v: u8| {
                let v = v as f32 / 255.;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
        };
        let (hi, lo) = if lum(a) > lum(b) { (lum(a), lum(b)) } else { (lum(b), lum(a)) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn writing_is_readable_on_every_surface() {
        for surface in [NIGHT, PANEL, RAISED, HOVER, PRESSED, MADDER] {
            for ink in [PARCHMENT, BRIGHT, LAMP] {
                assert!(contrast(ink, surface) >= 4.5, "{ink:?} on {surface:?}: {}", contrast(ink, surface));
            }
        }
        for surface in [NIGHT, PANEL, RAISED] {
            for ink in [FADED, GLASS, HARBOUR, TROUBLE] {
                assert!(contrast(ink, surface) >= 4.5, "{ink:?} on {surface:?}: {}", contrast(ink, surface));
            }
        }
    }

    #[test]
    fn the_theme_and_its_serif_load() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        settle(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading("Isle of Tango");
                ui.label(headline("A first fish"));
                seam(ui.painter(), pos2(0., 0.), 200., false);
            });
        });
        assert_eq!(ctx.style().visuals.selection.bg_fill, MADDER);
    }
}
