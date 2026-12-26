//! The look of everything that is not the island itself: rail, dock, popups.
//!
//! Direction: lamplight. Surfaces are the deep green of a hillside after
//! dark, writing is ivory, quiet writing is a green-grey, and the one warm
//! colour is the gold of a lit lamp: headlines, the thing to notice, and
//! whatever is switched on or chosen. Soft green is for live play and good
//! news. Red is kept for trouble alone, so nothing that is merely "on" reads
//! as an alarm. Each colour means one thing.
//!
//! Surfaces part by fill, never by outline: no rims on buttons, hairlines
//! barely darker than the panel. One humanist sans carries all writing
//! (Atkinson Hyperlegible when its file is beside the game, else Noto Sans);
//! rank is shown by size and colour, not by a second typeface.
//! Change the palette here, not in the panels.
use bevy_egui::egui::{
    self, Color32 as C, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, RichText,
    Stroke, TextStyle, vec2,
};

/// Night: the rail, badges on the map and the deepest wells.
pub(crate) const NIGHT: C = C::from_rgb(0x11, 0x1B, 0x19);
/// The dock, windows, menus and hover cards.
pub(crate) const PANEL: C = C::from_rgb(0x1C, 0x2C, 0x27);
/// A control at rest, under the pointer and held down.
pub(crate) const RAISED: C = C::from_rgb(46, 69, 61);
pub(crate) const HOVER: C = C::from_rgb(58, 86, 76);
pub(crate) const PRESSED: C = C::from_rgb(66, 97, 86);
/// A held button seen in the shadow of its own well.
pub(crate) const PUSHED: C = C::from_rgb(30, 46, 41);
/// Hairlines: a separator is a breath darker than a control, no more.
pub(crate) const EDGE: C = C::from_rgb(40, 60, 53);
/// Writing, and writing that matters less.
pub(crate) const PARCHMENT: C = C::from_rgb(0xF9, 0xF3, 0xDF);
pub(crate) const FADED: C = C::from_rgb(0xB4, 0xC9, 0xBC);
pub(crate) const BRIGHT: C = C::from_rgb(255, 252, 240);
/// Lamp light: headlines and the things to notice.
pub(crate) const LAMP: C = C::from_rgb(0xFF, 0xCF, 0x81);
/// Soft green: quiet labels, live play, good news.
pub(crate) const GLASS: C = C::from_rgb(0xB5, 0xEE, 0xB7);
/// Pale water: plans and routes.
pub(crate) const HARBOUR: C = C::from_rgb(160, 210, 224);
/// Lit: the fill of whatever is switched on or chosen, a lamp seen through
/// the green. (The name is from when this was madder red.)
pub(crate) const MADDER: C = C::from_rgb(98, 78, 30);
/// Ink for writing on a gold surface: the one button that matters most.
pub(crate) const ON_LAMP: C = C::from_rgb(0x1A, 0x22, 0x14);
/// Trouble, as text on a dark surface. The only red in the interface.
pub(crate) const TROUBLE: C = C::from_rgb(255, 150, 130);
/// A warning short of trouble: amber, warmer than the lamp.
pub(crate) const WARN: C = C::from_rgb(255, 170, 92);

/// A switch with its words: a slide switch in a slot. The knob is thrown
/// across and settles; the slot behind it is lit while on. Stands in for
/// egui's checkbox, whose box all but vanishes on a rimless dark panel.
pub(crate) fn tick(ui: &mut egui::Ui, on: &mut bool, text: &str) -> egui::Response {
    let font = TextStyle::Body.resolve(ui.style());
    let (wide, high) = (34_f32, 19_f32);
    // In a narrow panel the words wrap beside the switch, never past it.
    let room = (ui.available_width() - wide - 9.).max(40.);
    let words = ui.painter().layout(text.to_owned(), font, PARCHMENT, room);
    let size = vec2(wide + 9. + words.size().x, high.max(words.size().y) + 4.);
    let (rect, mut r) = ui.allocate_exact_size(size, egui::Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, text));
    if ui.is_rect_visible(rect) {
        let slot = egui::Rect::from_min_size(egui::pos2(rect.left(), rect.center().y - high / 2.), vec2(wide, high));
        let at = crate::console::throw(ui, r.id.with("throw"), *on);
        let p = ui.painter();
        p.rect_filled(slot, high / 2., C::from_rgb(7, 11, 10));
        // The lamp behind the knob shows as far as the knob has uncovered it.
        let lit = egui::Rect::from_min_max(slot.min, egui::pos2(slot.left() + high / 2. + (wide - high) * at.clamp(0., 1.), slot.bottom()));
        p.rect_filled(lit.shrink(2.), high / 2., MADDER.gamma_multiply(at.clamp(0., 1.)));
        let x = slot.left() + high / 2. + (wide - high) * at.clamp(-0.08, 1.08);
        let c = egui::pos2(x, slot.center().y);
        let knob = if *on { LAMP } else if r.hovered() { FADED } else { C::from_rgb(120, 140, 130) };
        p.circle_filled(c + vec2(0., 1.2), high / 2. - 1.5, C::from_black_alpha(120));
        p.circle_filled(c, high / 2. - 2.5, knob);
        p.circle_filled(c - vec2(0., 1.), high / 2. - 4.5, C::from_white_alpha(38));
        let ink = if r.hovered() { BRIGHT } else { PARCHMENT };
        p.galley(egui::pos2(slot.right() + 9., rect.center().y - words.size().y / 2.), words, ink);
    }
    r
}

/// The backing of a label over the island: night green, let through a little.
pub(crate) fn scrim(alpha: u8) -> C {
    C::from_rgba_unmultiplied(NIGHT.r(), NIGHT.g(), NIGHT.b(), alpha)
}

const SANS: &str = "island-sans";
const HYPERLEGIBLE: &str = "AtkinsonHyperlegible-Regular.ttf";

/// Atkinson Hyperlegible, when the file has been put with the game's fonts.
fn hyperlegible() -> Option<Vec<u8>> {
    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(root) = std::env::var("BEVY_ASSET_ROOT") {
        roots.push(root.into());
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        roots.push(dir);
    }
    roots.push(".".into());
    roots.push("crates/sim_preview".into());
    roots
        .iter()
        .find_map(|root| std::fs::read(root.join("assets/fonts").join(HYPERLEGIBLE)).ok())
        .filter(|bytes| bytes.len() > 10_000)
}

/// Fonts and colours for a context; the typeface shows from the next frame.
pub(crate) fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let face = match hyperlegible() {
        Some(bytes) => FontData::from_owned(bytes),
        None => FontData::from_static(include_bytes!("../assets/fonts/NotoSans-Regular.ttf")),
    };
    fonts.font_data.insert(SANS.into(), std::sync::Arc::new(face));
    // In front of egui's thin default face, which stays behind for symbols.
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, SANS.to_owned());
    ctx.set_fonts(fonts);

    ctx.style_mut(|st| {
        st.text_styles.insert(TextStyle::Body, FontId::proportional(15.));
        st.text_styles.insert(TextStyle::Button, FontId::proportional(15.));
        st.text_styles.insert(TextStyle::Small, FontId::proportional(12.5));
        st.text_styles.insert(TextStyle::Heading, FontId::proportional(21.));
        // Generous targets: a button is easy to hit and to tell from a label.
        st.spacing.button_padding = vec2(12., 7.);
        st.spacing.item_spacing = vec2(7., 7.);
        st.spacing.window_margin = egui::Margin::same(12);
        st.spacing.menu_margin = egui::Margin::same(8);
        let v = &mut st.visuals;
        v.dark_mode = true;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        // A popup stands off the island by its shadow, not by a rim.
        v.window_stroke = Stroke::NONE;
        v.window_shadow = egui::Shadow { offset: [0, 6], blur: 22, spread: 0, color: C::from_black_alpha(110) };
        v.popup_shadow = egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: C::from_black_alpha(110) };
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(10);
        v.extreme_bg_color = NIGHT;
        v.faint_bg_color = C::from_rgb(34, 52, 46);
        v.code_bg_color = NIGHT;
        v.hyperlink_color = GLASS;
        v.warn_fg_color = WARN;
        v.error_fg_color = TROUBLE;
        v.selection.bg_fill = MADDER;
        v.selection.stroke = Stroke::new(1_f32, BRIGHT);
        let r = CornerRadius::same(7);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = PANEL;
        w.noninteractive.weak_bg_fill = PANEL;
        w.noninteractive.bg_stroke = Stroke::new(1_f32, EDGE);
        w.noninteractive.fg_stroke = Stroke::new(1_f32, PARCHMENT);
        w.noninteractive.corner_radius = r;
        for (state, fill, ink) in [
            (&mut w.inactive, RAISED, PARCHMENT),
            (&mut w.hovered, HOVER, BRIGHT),
            (&mut w.active, PRESSED, BRIGHT),
            (&mut w.open, HOVER, BRIGHT),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            // No rims: the fill alone says pressable, lit or held.
            state.bg_stroke = Stroke::NONE;
            state.fg_stroke = Stroke::new(1_f32, ink);
            state.corner_radius = r;
            state.expansion = 0.;
        }
        // An ordinary button answers the hand: it swells a little under the
        // pointer and is pushed in, into shadow, while held.
        w.hovered.expansion = 1.;
        w.active.expansion = -1.5;
        w.active.bg_fill = PUSHED;
        w.active.weak_bg_fill = PUSHED;
    });
}

/// A story's headline: lamp-lit and a size above the writing under it.
pub(crate) fn headline(text: impl Into<String>) -> RichText {
    RichText::new(text).size(17.5).color(LAMP)
}

/// The one button that matters most where it stands: a lit lamp, dark ink.
/// Use it once in a view, for the thing worth doing next.
pub(crate) fn primary(text: impl Into<String>) -> crate::console::Key {
    crate::console::Key::lit(text)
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
        for surface in [NIGHT, PANEL, RAISED, HOVER, PRESSED, PUSHED, MADDER] {
            for ink in [PARCHMENT, BRIGHT, LAMP] {
                assert!(contrast(ink, surface) >= 4.5, "{ink:?} on {surface:?}: {}", contrast(ink, surface));
            }
        }
        for surface in [NIGHT, PANEL, RAISED] {
            for ink in [FADED, GLASS, HARBOUR, TROUBLE, WARN] {
                assert!(contrast(ink, surface) >= 4.5, "{ink:?} on {surface:?}: {}", contrast(ink, surface));
            }
        }
    }

    #[test]
    fn a_lit_button_is_readable_and_red_means_only_trouble() {
        assert!(contrast(ON_LAMP, LAMP) >= 7., "{}", contrast(ON_LAMP, LAMP));
        // Whatever is switched on is warm, not red.
        assert!(MADDER.g() > MADDER.b() && MADDER.r() < 140);
        assert!(TROUBLE.r() > 240 && TROUBLE.r() as i32 - TROUBLE.g() as i32 > 80);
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
