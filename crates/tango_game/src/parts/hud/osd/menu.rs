// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The operating menu (`crate::osd`), in the same lettering as the readings
//! under it: a line for each tool with how it stands and the button it is
//! on, and the line in hand turned dark on light. It keeps to the left, off
//! the road.

use super::super::*;
use super::{letter, scale, space};
use crate::osd::{Leaf, Slot, Tool, at_the_wheel, list};

const WIDE: f32 = 372.0;
const LINE: f32 = 22.0;
/// How many tools show at once.
const ROWS: usize = 9;
/// Letters across the menu, at the size words are set in.
const SIZE: f32 = 15.0;

/// One line of the page: words on the left, how it stands, what it is on.
struct Line {
    words: String,
    state: String,
    cap: String,
    ink: Color32,
    chosen: bool,
}

fn line(words: impl Into<String>, ink: Color32) -> Line {
    Line { words: words.into(), state: String::new(), cap: String::new(), ink, chosen: false }
}

fn tool_line(play: &Play, tool: Tool, chosen: bool, steps: bool) -> Line {
    let (state, bad) = tool.state(play);
    let state = if chosen && steps { format!("< {state} >") } else { state };
    Line { words: tool.label(play), state, cap: tool.cap(play).unwrap_or_default(), ink: if bad { AMBER } else { GLOW }, chosen }
}

/// Words broken to fit the width.
fn wrapped(text: &str, ink: Color32, out: &mut Vec<Line>) {
    const ACROSS: usize = 38;
    let mut row = String::new();
    for word in text.split_whitespace() {
        if !row.is_empty() && row.chars().count() + 1 + word.chars().count() > ACROSS {
            out.push(line(std::mem::take(&mut row), ink));
        }
        if !row.is_empty() {
            row.push(' ');
        }
        row.push_str(word);
    }
    out.push(line(row, ink));
}

fn page(play: &Play) -> (Vec<Line>, String) {
    let (tool, pad) = (play.osd.at, &play.pad);
    let mut out = Vec::new();
    match play.osd.leaf {
        Leaf::List => {
            let list = list(play);
            let at = list.iter().position(|t| *t == tool).unwrap_or(0);
            let from = at.saturating_sub(ROWS / 2).min(list.len().saturating_sub(ROWS));
            out.extend(list.iter().enumerate().skip(from).take(ROWS).map(|(k, t)| tool_line(play, *t, k == at, t.steps(play))));
            // Which of them these are.
            let count = format!("{}/{}", at + 1, list.len());
            (out, pad.say("<ENTER> work  <\\> about  </> rebind  <BACKSPACE> close", "{A} work  {X} about  {Y} rebind  {B} close") + "  " + &count)
        }
        Leaf::About => {
            let setting = tool.setting(play);
            out.push(tool_line(play, tool, setting.is_none(), tool.steps(play)));
            wrapped(tool.does(), DIM, &mut out);
            for (text, bad) in tool.about(play) {
                wrapped(&text, if bad { AMBER } else { GLOW }, &mut out);
            }
            if let Some((name, value)) = setting {
                out.push(Line { state: format!("< {value} >"), chosen: true, ..line(name, GLOW) });
            }
            (out, pad.say("<ENTER> work  </> rebind  <BACKSPACE> back", "{A} work  {Y} rebind  {B} back"))
        }
        Leaf::Bind(asked) => {
            let name = tool.label(play);
            let what = if pad.active { "button" } else { "key" };
            out.push(tool_line(play, tool, true, false));
            match asked {
                Some(slot) => {
                    let cap = slot.cap(play);
                    wrapped(&format!("{cap} is {} now.", slot.does(play).unwrap_or_default()), AMBER, &mut out);
                    wrapped(&format!("Press {cap} again to put {name} on it."), GLOW, &mut out);
                    if matches!(slot, Slot::Pad(crate::pad::Btn::Lb | crate::pad::Btn::Rb | crate::pad::Btn::R3)) {
                        wrapped("The crane keeps it while it is in hand.", DIM, &mut out);
                    }
                }
                None => {
                    wrapped(&format!("Press the {what} it should be on."), GLOW, &mut out);
                    if let Some(slot) = play.settings.binds.slot(tool, pad.active) {
                        wrapped(&format!("Press {} to take it off there.", slot.cap(play)), DIM, &mut out);
                    }
                }
            }
            if let Some(why) = play.osd.refused {
                wrapped(why, AMBER, &mut out);
            }
            (out, pad.say("<BACKSPACE> leave it", "{B} leave it"))
        }
    }
}

/// How far up the menu reaches, so that what stands over the readings can
/// stand over it.
pub(in super::super) fn top(ctx: &egui::Context, play: &Play) -> Option<f32> {
    if !play.osd.open || !at_the_wheel(play) {
        return None;
    }
    let rows = page(play).0.len() as f32 + 1.0;
    Some(space(ctx, play).top() - (rows * LINE + 26.0) * scale(ctx))
}

pub(in super::super) fn menu(ctx: &egui::Context, play: &Play) {
    let Some(top) = top(ctx, play) else { return };
    let s = scale(ctx);
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("osd-menu")));
    let (lines, keys) = page(play);
    let left = space(ctx, play).left();
    let size = V2::new(WIDE, (lines.len() as f32 + 1.0) * LINE + 12.0) * s;
    let back = Rect::from_min_size(Pos2::new(left - 8.0 * s, top), size + V2::new(16.0 * s, 0.0));
    // Enough of a shade to read by over snow, and the road still shows through.
    p.rect_filled(back, 0.0, Color32::from_black_alpha(175));
    let mut foot = top + (LINE + 3.0) * s;
    let wide = |text: &str| p.layout_no_wrap(text.to_owned(), mono(SIZE * s), GLOW).size().x;
    for l in &lines {
        let bar = Rect::from_min_max(Pos2::new(back.left(), foot - (LINE - 2.0) * s), Pos2::new(back.right(), foot + 2.0 * s));
        if l.chosen {
            p.rect_filled(bar, 0.0, l.ink);
        }
        let put = |x: f32, text: &str, ink: Color32| {
            if l.chosen {
                p.text(Pos2::new(x, foot), Align2::LEFT_BOTTOM, text, mono(SIZE * s), Color32::BLACK);
            } else {
                letter(&p, Pos2::new(x, foot), SIZE, s, text, ink);
            }
        };
        put(left, &l.words, l.ink);
        put(left + 150.0 * s, &l.state, l.ink);
        if !l.cap.is_empty() {
            put(left + WIDE * s - wide(&l.cap), &l.cap, DIM);
        }
        foot += LINE * s;
    }
    letter(&p, Pos2::new(left, foot + 2.0 * s), 11.0, s, &keys, DIM);
}
