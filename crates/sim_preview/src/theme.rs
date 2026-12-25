//! The look of everything that is not the island itself: rail, dock, popups.
//!
//! Direction: the interface is the island after dark, seen calmly. Surfaces
//! are a slate night with only a breath of sea blue, writing is a soft bone
//! white, headlines are warm lamp light kept well short of yellow, and
//! whatever is switched on is painted madder red. One humanist sans (Noto
//! Sans) at a regular weight carries all writing; rank is shown by size and
//! colour, not by a second typeface. Surfaces part by colour alone.
//! Change the palette here, not in the panels.
use bevy_egui::egui::{
    self, Color32 as C, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, RichText,
    Stroke, TextStyle, vec2,
};

/// Night: the rail, badges on the map and the deepest wells.
pub(crate) const NIGHT: C = C::from_rgb(18, 23, 31);
/// The dock, windows, menus and hover cards.
pub(crate) const PANEL: C = C::from_rgb(27, 33, 43);
/// A control at rest, under the pointer and held down.
pub(crate) const RAISED: C = C::from_rgb(45, 54, 68);
pub(crate) const HOVER: C = C::from_rgb(60, 72, 91);
pub(crate) const PRESSED: C = C::from_rgb(68, 81, 102);
/// Hairlines: separators and the rim of a window.
pub(crate) const EDGE: C = C::from_rgb(64, 73, 88);
/// Writing, and writing that matters less.
pub(crate) const PARCHMENT: C = C::from_rgb(224, 221, 211);
pub(crate) const FADED: C = C::from_rgb(160, 163, 160);
pub(crate) const BRIGHT: C = C::from_rgb(244, 241, 233);
/// Lamp light: headlines and the things to notice.
pub(crate) const LAMP: C = C::from_rgb(233, 198, 132);
/// Sea glass: quiet labels, live play, good news.
pub(crate) const GLASS: C = C::from_rgb(142, 200, 186);
/// Harbour blue: plans and routes.
pub(crate) const HARBOUR: C = C::from_rgb(146, 184, 214);
/// Madder red: whatever is switched on or chosen.
pub(crate) const MADDER: C = C::from_rgb(140, 60, 46);
/// Trouble, as text on a dark surface.
pub(crate) const TROUBLE: C = C::from_rgb(230, 152, 132);

const SANS: &str = "island-sans";

/// Fonts and colours for a context; the typeface shows from the next frame.
pub(crate) fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        SANS.into(),
        std::sync::Arc::new(FontData::from_static(include_bytes!("../assets/fonts/NotoSans-Regular.ttf"))),
    );
    // In front of egui's thin default face, which stays behind for symbols.
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, SANS.to_owned());
    ctx.set_fonts(fonts);

    ctx.style_mut(|st| {
        st.text_styles.insert(TextStyle::Body, FontId::proportional(14.));
        st.text_styles.insert(TextStyle::Button, FontId::proportional(14.));
        st.text_styles.insert(TextStyle::Small, FontId::proportional(12.));
        st.text_styles.insert(TextStyle::Heading, FontId::proportional(20.));
        // Generous targets: a button is easy to hit and to tell from a label.
        st.spacing.button_padding = vec2(11., 6.);
        st.spacing.item_spacing = vec2(7., 6.);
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

/// A story's headline: lamp-lit and a size above the writing under it.
pub(crate) fn headline(text: impl Into<String>) -> RichText {
    RichText::new(text).size(16.5).color(LAMP)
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
    fn the_theme_and_its_typeface_load() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading("Isle of Tango");
                ui.label(headline("A first fish"));
            });
        });
        assert_eq!(ctx.style().visuals.selection.bg_fill, MADDER);
    }
}
