//! Painted pictograms for the controls a player uses most.
//!
//! Every icon is a few strokes in a unit square, drawn by the egui painter in
//! the colour of the button's own text, so it follows hover, selection and
//! disabled states and needs no texture. The subjects come from the island
//! where one fits: a volcano over the sea for the map, a stone oil lamp for
//! stories, a gull for the free camera, a visor spiral for a life.
use bevy_egui::egui::{self, Color32, Pos2, Rect, Response, RichText, Shape, Stroke, Ui, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
    Pause,
    Play,
    Skip,
    Back,
    Forward,
    Find,
    Map,
    Spirit,
    Lamp,
    Bot,
    Book,
    Gull,
    Roof,
    Cutaway,
    Stairs,
    Eye,
    Follow,
    Pin,
    Pinned,
    Clock,
    Spiral,
    Fish,
    Target,
    Pot,
    Die,
    Grid,
    Ball,
    Runner,
    Visit,
    Help,
    Amends,
    Meal,
    Share,
    Cairn,
}

/// Leading room for the icon inside an ordinary egui button label.
const PAD: &str = "       ";

/// The label with room for an icon in front of it.
pub(crate) fn pad(text: impl AsRef<str>) -> String {
    format!("{PAD}{}", text.as_ref())
}

/// An ordinary button with a pictogram before its label.
pub(crate) fn button(ui: &mut Ui, icon: Icon, text: impl AsRef<str>) -> Response {
    action(ui, icon, text.as_ref(), None, None)
}

/// A key with a pictogram before its words; `tint` colours both and
/// `fill` gives the key a face of its own.
pub(crate) fn action(ui: &mut Ui, icon: Icon, text: &str, tint: Option<Color32>, fill: Option<Color32>) -> Response {
    let mut label = RichText::new(text);
    if let Some(color) = tint {
        label = label.color(color).strong();
    }
    let mut key = crate::console::Key::new(label).icon(icon, tint);
    if let Some(color) = fill {
        key = key.fill(color);
    }
    ui.add(key)
}

pub(crate) fn button_enabled(ui: &mut Ui, enabled: bool, icon: Icon, text: impl AsRef<str>) -> Response {
    ui.add_enabled(enabled, crate::console::Key::new(text.as_ref()).icon(icon, None))
}

/// A button whose label and pictogram share one accent colour.
pub(crate) fn tinted(ui: &mut Ui, icon: Icon, text: impl AsRef<str>, color: Color32) -> Response {
    action(ui, icon, text.as_ref(), Some(color), None)
}


pub(crate) fn selectable(ui: &mut Ui, on: bool, icon: Icon, text: impl AsRef<str>) -> Response {
    if egui::containers::menu::is_in_menu(ui) {
        let r = ui.selectable_label(on, pad(text));
        mark(ui, &r, icon, on, None);
        return r;
    }
    ui.add(crate::console::Key::new(text.as_ref()).icon(icon, None).on(on))
}

/// Width and height of a button on the control rail.
pub(crate) const RAIL: f32 = 60.;
pub(crate) const RAIL_HEIGHT: f32 = 46.;
const RAIL_SHORT: f32 = 35.;

/// One button of the control rail: a large pictogram with its name under it,
/// lit while `on`. Its hint opens beside it under the pointer or keyboard
/// focus, over the island, so nothing on the rail moves.
pub(crate) fn rail(ui: &mut Ui, icon: Icon, name: &str, hint: &str, on: bool) -> Response {
    rail_button(ui, Some(icon), None, name, hint, on, true, None)
}

/// The word under a rail pictogram: the button's name, or a shorter one
/// where the name would not fit the rail.
fn rail_word(name: &str) -> &str {
    match name {
        "Skip ahead" => "Skip",
        "Free camera" => "Fly",
        "Upper floor" => "Upstairs",
        other => other,
    }
}

/// A rail button with every choice spelled out: a `caption` in place of its
/// name under the pictogram, a disabled state, an accent colour.
#[allow(clippy::too_many_arguments)]
pub(crate) fn rail_button(
    ui: &mut Ui,
    icon: Option<Icon>,
    caption: Option<&str>,
    name: &str,
    hint: &str,
    on: bool,
    enabled: bool,
    tint: Option<Color32>,
) -> Response {
    rail_key(ui, caption, name, hint, on, enabled, tint, |p, rect, ink| {
        if let Some(icon) = icon {
            p.extend(shapes(icon, rect, ink));
        }
        icon.is_some()
    })
}

/// A key of the rail: it stands on the plate, travels under the pointer and
/// stays down, lit, while `on`. `picture` draws in the square it is given
/// and says whether it drew; without a picture the word fills the key.
#[allow(clippy::too_many_arguments)]
pub(crate) fn rail_key(
    ui: &mut Ui,
    caption: Option<&str>,
    name: &str,
    hint: &str,
    on: bool,
    enabled: bool,
    tint: Option<Color32>,
    picture: impl FnOnce(&egui::Painter, Rect, Color32) -> bool,
) -> Response {
    use crate::{console, theme};
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    // A short window gets a closer rail, so its last button is never lost.
    let roomy = ui.ctx().content_rect().height() >= 800.;
    let (rect, r) = ui.allocate_exact_size(vec2(RAIL, if roomy { RAIL_HEIGHT } else { RAIL_SHORT }), sense);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, name));
    let lit = enabled && (r.hovered() || r.has_focus());
    if ui.is_rect_visible(rect) {
        let look = console::Look {
            on,
            enabled,
            hovered: r.hovered(),
            held: r.is_pointer_button_down_on(),
            focus: r.has_focus(),
            fill: None,
        };
        let depth = if roomy { 4. } else { 3. };
        let face = console::key(ui, r.id.with("travel"), rect.shrink2(vec2(2., 1.)), depth, 9., look);
        let p = ui.painter();
        let mut ink = tint.unwrap_or(if on { theme::LAMP } else if lit { theme::BRIGHT } else { theme::PARCHMENT });
        let mut word_ink = if on || lit || tint.is_some() { ink } else { theme::FADED };
        if !enabled {
            ink = ink.gamma_multiply(0.3);
            word_ink = word_ink.gamma_multiply(0.4);
        }
        let c = face.center();
        let word = caption.unwrap_or_else(|| rail_word(name));
        let (side, top, drop) = if roomy { (20., 14., 2.5) } else { (16., 9.5, 1.) };
        if picture(p, Rect::from_center_size(pos2(c.x, face.top() + top), vec2(side, side)), ink) {
            p.text(pos2(c.x, face.bottom() - drop), egui::Align2::CENTER_BOTTOM, word, egui::FontId::proportional(11.), word_ink);
        } else {
            p.text(c, egui::Align2::CENTER_CENTER, word, egui::FontId::proportional(14.), ink);
        }
        // Headless UI tests find controls by their text.
        #[cfg(test)]
        if word != name {
            p.text(c, egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(13.), Color32::TRANSPARENT);
        }
    }
    let menu_open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&r));
    if (r.hovered() || r.has_focus()) && !menu_open {
        flyout(ui.ctx(), rect, name, hint, theme::BRIGHT);
    }
    r
}

/// The label that opens beside a rail button. Painted above everything and
/// never laid out, so it cannot push a neighbour or take a click.
pub(crate) fn flyout(ctx: &egui::Context, anchor: Rect, name: &str, hint: &str, ink: Color32) {
    use crate::theme;
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new(("rail flyout", name))));
    let title = p.layout_no_wrap(name.to_owned(), egui::FontId::proportional(15.), ink);
    let body = (!hint.is_empty())
        .then(|| p.layout(hint.to_owned(), egui::FontId::proportional(12.5), theme::FADED, 290.));
    let body_size = body.as_ref().map_or(vec2(0., 0.), |b| b.size() + vec2(0., 3.));
    let size = vec2(title.size().x.max(body_size.x) + 22., (title.size().y + body_size.y + 14.).max(anchor.height()));
    let screen = ctx.content_rect();
    let top = anchor.top().min(screen.bottom() - size.y - 4.).max(screen.top() + 4.);
    let rect = Rect::from_min_size(pos2(anchor.right() + 9., top), size);
    // Stands off the island by a soft shadow, not a rim.
    p.rect_filled(rect.translate(vec2(0., 3.)).expand(2.), 12., Color32::from_black_alpha(70));
    p.rect_filled(rect, 10., theme::PANEL);
    let y = if body.is_some() { rect.top() + 7. } else { rect.center().y - title.size().y * 0.5 };
    let height = title.size().y;
    p.galley(pos2(rect.left() + 11., y), title, ink);
    if let Some(body) = body {
        p.galley(pos2(rect.left() + 11., y + height + 3.), body, theme::FADED);
    }
}

/// Draws the pictogram over the padded start of a button already laid out.
pub(crate) fn mark(ui: &Ui, r: &Response, icon: Icon, selected: bool, tint: Option<Color32>) {
    let centred = false;
    if !ui.is_rect_visible(r.rect) {
        return;
    }
    let font = egui::TextStyle::Button.resolve(ui.style());
    let width = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE).size().x;
    let room = width(&format!("x{PAD}x")) - width("xx");
    let side = (room - 5.).min(r.rect.height() - 3.).max(8.);
    let x = if centred { r.rect.center().x } else { r.rect.left() + ui.spacing().button_padding.x + side * 0.5 };
    let rect = Rect::from_center_size(pos2(x, r.rect.center().y), vec2(side, side));
    let mut color = tint.unwrap_or_else(|| ui.style().interact_selectable(r, selected).text_color());
    if !r.enabled() {
        color = color.gamma_multiply(0.4);
    }
    ui.painter().extend(shapes(icon, rect, color));
}

/// The strokes of one icon inside `rect`.
pub(crate) fn shapes(icon: Icon, rect: Rect, color: Color32) -> Vec<Shape> {
    let s = rect.width();
    let p = |x: f32, y: f32| pos2(rect.left() + x * s, rect.top() + y * s);
    let pen = Stroke::new((s * 0.11).clamp(1.2, 2.4), color);
    let line = |points: &[(f32, f32)]| Shape::line(points.iter().map(|&(x, y)| p(x, y)).collect(), pen);
    let fill = |points: &[(f32, f32)]| {
        Shape::convex_polygon(points.iter().map(|&(x, y)| p(x, y)).collect(), color, Stroke::NONE)
    };
    let ring = |x: f32, y: f32, r: f32| Shape::circle_stroke(p(x, y), r * s, pen);
    let dot = |x: f32, y: f32, r: f32| Shape::circle_filled(p(x, y), r * s, color);
    // Part of a circle, angles in turns clockwise from east.
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| {
        let points: Vec<Pos2> = (0..=12)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / 12.) * std::f32::consts::TAU;
                p(x + r * a.cos(), y + r * a.sin())
            })
            .collect();
        Shape::line(points, pen)
    };
    match icon {
        Icon::Fish => vec![
            line(&[(0.25, 0.5), (0.45, 0.27), (0.71, 0.28), (0.96, 0.5),
                    (0.71, 0.72), (0.45, 0.73), (0.25, 0.5)]),
            fill(&[(0.06, 0.22), (0.33, 0.5), (0.06, 0.78)]),
            dot(0.7, 0.46, 0.07),
        ],
        Icon::Target => vec![ring(0.5, 0.5, 0.44), ring(0.5, 0.5, 0.24), dot(0.5, 0.5, 0.07)],
        Icon::Pot => vec![
            line(&[(0.15, 0.46), (0.22, 0.88), (0.78, 0.88), (0.85, 0.46)]),
            line(&[(0.03, 0.44), (0.97, 0.44)]),
            line(&[(0.33, 0.27), (0.4, 0.07)]), line(&[(0.59, 0.27), (0.66, 0.07)]),
        ],
        Icon::Die => vec![
            line(&[(0.1, 0.1), (0.9, 0.1), (0.9, 0.9), (0.1, 0.9), (0.1, 0.1)]),
            dot(0.3, 0.7, 0.09), dot(0.5, 0.5, 0.09), dot(0.7, 0.3, 0.09),
        ],
        Icon::Grid => vec![
            line(&[(0.34, 0.05), (0.34, 0.95)]), line(&[(0.66, 0.05), (0.66, 0.95)]),
            line(&[(0.05, 0.34), (0.95, 0.34)]), line(&[(0.05, 0.66), (0.95, 0.66)]),
        ],
        Icon::Ball => vec![
            ring(0.5, 0.5, 0.44),
            fill(&[(0.5, 0.28), (0.72, 0.44), (0.64, 0.68), (0.36, 0.68), (0.28, 0.44)]),
            line(&[(0.5, 0.06), (0.5, 0.32)]), line(&[(0.1, 0.34), (0.32, 0.45)]),
            line(&[(0.9, 0.34), (0.68, 0.45)]), line(&[(0.24, 0.85), (0.38, 0.64)]),
            line(&[(0.76, 0.85), (0.62, 0.64)]),
        ],
        Icon::Runner => vec![
            dot(0.67, 0.14, 0.12),
            line(&[(0.15, 0.43), (0.36, 0.28), (0.56, 0.35), (0.72, 0.51), (0.93, 0.36)]),
            line(&[(0.56, 0.35), (0.4, 0.61), (0.68, 0.72), (0.72, 0.96)]),
            line(&[(0.4, 0.61), (0.23, 0.82), (0.04, 0.72)]),
        ],
        Icon::Visit => vec![
            line(&[(0.05, 0.47), (0.5, 0.09), (0.95, 0.47)]),
            line(&[(0.18, 0.37), (0.18, 0.9), (0.82, 0.9), (0.82, 0.37)]),
            fill(&[(0.4, 0.52), (0.6, 0.52), (0.6, 0.9), (0.4, 0.9)]),
        ],
        Icon::Help => vec![
            dot(0.25, 0.39, 0.12), dot(0.75, 0.39, 0.12),
            line(&[(0.05, 0.93), (0.05, 0.64), (0.35, 0.64), (0.5, 0.45),
                    (0.65, 0.64), (0.95, 0.64), (0.95, 0.93)]),
            line(&[(0.08, 0.13), (0.92, 0.13)]),
        ],
        Icon::Amends => vec![
            arc(0.29, 0.36, 0.22, 0.39, 1.), arc(0.71, 0.36, 0.22, 0.5, 1.11),
            line(&[(0.12, 0.5), (0.5, 0.9), (0.88, 0.5)]),
        ],
        // Three courses of stones and a rag on a stick: the island wiki.
        Icon::Cairn => vec![
            line(&[(0.08, 0.93), (0.2, 0.68), (0.8, 0.68), (0.92, 0.93), (0.08, 0.93)]),
            line(&[(0.24, 0.68), (0.33, 0.46), (0.69, 0.46), (0.76, 0.68)]),
            line(&[(0.38, 0.46), (0.44, 0.29), (0.6, 0.29), (0.64, 0.46)]),
            line(&[(0.5, 0.29), (0.5, 0.04)]),
            fill(&[(0.5, 0.04), (0.82, 0.11), (0.5, 0.19)]),
        ],
        Icon::Meal | Icon::Share => vec![
            arc(0.5, 0.52, 0.39, 0., 0.5), line(&[(0.05, 0.52), (0.95, 0.52)]),
            if icon == Icon::Meal {
                arc(0.5, 0.5, 0.31, 0.5, 1.)
            } else {
                line(&[(0.2, 0.24), (0.8, 0.24), (0.58, 0.06), (0.8, 0.24), (0.58, 0.42)])
            },
        ],
        Icon::Pause => vec![
            fill(&[(0.2, 0.14), (0.41, 0.14), (0.41, 0.86), (0.2, 0.86)]),
            fill(&[(0.59, 0.14), (0.8, 0.14), (0.8, 0.86), (0.59, 0.86)]),
        ],
        Icon::Play => vec![fill(&[(0.22, 0.1), (0.9, 0.5), (0.22, 0.9)])],
        Icon::Skip => vec![
            fill(&[(0.1, 0.12), (0.64, 0.5), (0.1, 0.88)]),
            fill(&[(0.74, 0.12), (0.9, 0.12), (0.9, 0.88), (0.74, 0.88)]),
        ],
        Icon::Back => vec![
            line(&[(0.9, 0.5), (0.14, 0.5)]),
            line(&[(0.46, 0.18), (0.12, 0.5), (0.46, 0.82)]),
        ],
        Icon::Forward => vec![
            line(&[(0.1, 0.5), (0.86, 0.5)]),
            line(&[(0.54, 0.18), (0.88, 0.5), (0.54, 0.82)]),
        ],
        Icon::Find => vec![ring(0.4, 0.4, 0.28), line(&[(0.61, 0.61), (0.92, 0.92)])],
        // A volcano standing in the sea.
        Icon::Map => vec![
            line(&[(0.04, 0.68), (0.28, 0.5), (0.4, 0.16), (0.5, 0.27), (0.6, 0.16), (0.74, 0.5), (0.96, 0.68)]),
            line(&[(0.04, 0.9), (0.2, 0.83), (0.36, 0.9), (0.52, 0.83), (0.68, 0.9), (0.84, 0.83), (0.96, 0.9)]),
        ],
        // The machine spirit: a four-pointed spark.
        Icon::Spirit => vec![
            fill(&[(0.5, 0.0), (0.63, 0.37), (0.5, 0.5), (0.37, 0.37)]),
            fill(&[(1.0, 0.5), (0.63, 0.63), (0.5, 0.5), (0.63, 0.37)]),
            fill(&[(0.5, 1.0), (0.37, 0.63), (0.5, 0.5), (0.63, 0.63)]),
            fill(&[(0.0, 0.5), (0.37, 0.37), (0.5, 0.5), (0.37, 0.63)]),
        ],
        // A stone oil lamp, the light stories are told by.
        Icon::Lamp => vec![
            fill(&[(0.5, 0.02), (0.66, 0.32), (0.5, 0.5), (0.34, 0.32)]),
            line(&[(0.06, 0.6), (0.94, 0.6)]),
            arc(0.5, 0.52, 0.42, 0.06, 0.44),
        ],
        // A cooler on wheels with its arm up.
        Icon::Bot => vec![
            line(&[(0.14, 0.34), (0.86, 0.34), (0.86, 0.72), (0.14, 0.72), (0.14, 0.34)]),
            ring(0.3, 0.82, 0.1),
            ring(0.7, 0.82, 0.1),
            line(&[(0.62, 0.34), (0.74, 0.1), (0.94, 0.16)]),
        ],
        Icon::Book => vec![
            line(&[(0.5, 0.24), (0.5, 0.88)]),
            line(&[(0.5, 0.24), (0.3, 0.14), (0.06, 0.2), (0.06, 0.82), (0.3, 0.78), (0.5, 0.88)]),
            line(&[(0.5, 0.24), (0.7, 0.14), (0.94, 0.2), (0.94, 0.82), (0.7, 0.78), (0.5, 0.88)]),
        ],
        Icon::Gull => vec![
            line(&[(0.02, 0.5), (0.14, 0.36), (0.3, 0.32), (0.42, 0.42), (0.5, 0.62)]),
            line(&[(0.5, 0.62), (0.58, 0.42), (0.7, 0.32), (0.86, 0.36), (0.98, 0.5)]),
        ],
        Icon::Roof => vec![
            fill(&[(0.5, 0.08), (0.98, 0.5), (0.02, 0.5)]),
            line(&[(0.2, 0.5), (0.2, 0.9), (0.8, 0.9), (0.8, 0.5)]),
        ],
        // Walls with the roof off and someone inside.
        Icon::Cutaway => vec![
            line(&[(0.12, 0.28), (0.12, 0.9), (0.88, 0.9), (0.88, 0.28)]),
            dot(0.5, 0.58, 0.16),
        ],
        Icon::Stairs => vec![line(&[
            (0.06, 0.9), (0.34, 0.9), (0.34, 0.63), (0.62, 0.63), (0.62, 0.36), (0.92, 0.36), (0.92, 0.1),
        ])],
        Icon::Eye => vec![
            line(&[(0.02, 0.5), (0.24, 0.27), (0.5, 0.2), (0.76, 0.27), (0.98, 0.5)]),
            line(&[(0.02, 0.5), (0.24, 0.73), (0.5, 0.8), (0.76, 0.73), (0.98, 0.5)]),
            dot(0.5, 0.5, 0.14),
        ],
        // Keep someone in the middle of the view.
        Icon::Follow => vec![
            ring(0.5, 0.5, 0.3),
            dot(0.5, 0.5, 0.1),
            line(&[(0.5, 0.0), (0.5, 0.2)]),
            line(&[(0.5, 0.8), (0.5, 1.0)]),
            line(&[(0.0, 0.5), (0.2, 0.5)]),
            line(&[(0.8, 0.5), (1.0, 0.5)]),
        ],
        Icon::Pin | Icon::Pinned => {
            let point = |i: usize| {
                let a = (i as f32 / 10. - 0.25) * std::f32::consts::TAU;
                let r = if i % 2 == 0 { 0.5 } else { 0.21 };
                p(0.5 + r * a.cos(), 0.53 + r * a.sin())
            };
            if icon == Icon::Pin {
                vec![Shape::closed_line((0..10).map(point).collect(), pen)]
            } else {
                (0..5)
                    .map(|k| {
                        let tip = 2 * k;
                        Shape::convex_polygon(
                            vec![point(tip), point(tip + 1), p(0.5, 0.53), point((tip + 9) % 10)],
                            color,
                            Stroke::NONE,
                        )
                    })
                    .collect()
            }
        }
        Icon::Clock => vec![ring(0.5, 0.5, 0.44), line(&[(0.5, 0.2), (0.5, 0.5), (0.72, 0.62)])],
        // The volute painted on a bentwood visor: a life unwinding.
        Icon::Spiral => {
            let points: Vec<Pos2> = (0..=40)
                .map(|i| {
                    let t = i as f32 / 40.;
                    let a = t * 2.25 * std::f32::consts::TAU;
                    let r = 0.06 + 0.42 * t;
                    p(0.5 + r * a.cos(), 0.5 + r * a.sin())
                })
                .collect();
            vec![Shape::line(points, pen)]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Icon; 33] = [
        Icon::Bot,
        Icon::Pause, Icon::Play, Icon::Skip, Icon::Back, Icon::Forward, Icon::Find,
        Icon::Map, Icon::Spirit, Icon::Lamp, Icon::Book, Icon::Gull, Icon::Roof,
        Icon::Cutaway, Icon::Stairs, Icon::Eye, Icon::Follow, Icon::Pin, Icon::Pinned, Icon::Clock,
        Icon::Spiral, Icon::Fish, Icon::Target, Icon::Pot, Icon::Die, Icon::Grid, Icon::Ball, Icon::Runner, Icon::Visit, Icon::Help, Icon::Amends, Icon::Meal, Icon::Share,
    ];

    /// An icon that strays outside its square would run into the label.
    #[test]
    fn every_icon_stays_inside_its_square() {
        let rect = Rect::from_min_size(pos2(40., 20.), vec2(14., 14.));
        for icon in ALL {
            let drawn = shapes(icon, rect, Color32::WHITE);
            assert!(!drawn.is_empty(), "{icon:?} draws nothing");
            for shape in drawn {
                let b = shape.visual_bounding_rect();
                assert!(rect.expand(1.5).contains_rect(b), "{icon:?} leaves its square: {b:?}");
            }
        }
    }

    /// Two controls must never share a picture.
    #[test]
    fn no_two_icons_are_drawn_alike() {
        let rect = Rect::from_min_size(pos2(0., 0.), vec2(16., 16.));
        let drawn: Vec<String> =
            ALL.iter().map(|&i| format!("{:?}", shapes(i, rect, Color32::WHITE))).collect();
        for a in 0..ALL.len() {
            for b in a + 1..ALL.len() {
                assert_ne!(drawn[a], drawn[b], "{:?} and {:?} look the same", ALL[a], ALL[b]);
            }
        }
    }
}
