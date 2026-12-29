// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What people are saying to each other, over the head of whoever has the
//! floor. From across the street it is a card of the same pictures the job
//! boards use. Pull up beside them, or put a camera there, and the words
//! come up under the nearest conversation. One at a time: the rest of them
//! round a fire stay pictures until their turn.

use super::*;
use crate::pictures::{TALL, WIDE, picture};
use tango_core::cinema::Subject;
use tango_core::gossip::{CARRIES, EARSHOT};
use tango_core::icon::Icon;
use tango_core::people::{PERCH, Resident, Tale, rooms};

const CARD: Color32 = Color32::from_rgb(238, 232, 213);
/// The map's pencil, for somewhere it has only heard of.
const PENCIL: Color32 = Color32::from_rgb(168, 62, 44);
/// A face smaller than this on the screen is too far off to follow, points.
const FAINT: f32 = 5.0;
/// And one this big is as good as standing beside them.
const CLOSE: f32 = 15.0;
/// How far off anybody's talk is worth looking for, m.
const RANGE: f32 = 45.0;
/// At most this many at once: round a fire they talk in pairs.
const VOICES: usize = 3;

struct Said {
    away: f32,
    /// Where the card's tail points, and how big their face is there.
    tip: Pos2,
    pictures: Vec<Icon>,
    words: Option<String>,
    /// It put somewhere new on the map.
    noted: bool,
    /// How to say yes and how to say no, for somebody who wants to know.
    hint: Option<String>,
    shown: f32,
}

/// `look` puts a point in the world on the screen, `eye` is the camera.
pub(super) fn speech(ctx: &egui::Context, play: &Play, eye: Vec3, look: impl Fn(Vec3) -> Option<Pos2>, up: Vec3) {
    let game = &play.game;
    let driving = matches!(play.cam, crate::CamMode::Chase | crate::CamMode::Mount);
    let r = &game.rover;
    // The rover has to have pulled up to hear over its own wheels.
    let stopped = r.vel.length() < 1.0;
    let hears = |p: &Resident, face: f32, carries: f32| if driving { stopped && p.pos.distance(r.pos) < carries } else { face > CLOSE };
    // Whichever pair is nearest whoever is listening has the ear.
    let ear = if driving { r.pos } else { eye };
    // Indoors it is through the glass, or from in there with them.
    let sees = |p: &Resident, head: Vec3| match &p.room {
        Some(room) => rooms::sees_in(&game.world.obstacles[room.house], eye, head),
        None => tango_core::cinema::sees(&game.world, eye, head),
    };
    let talking = |p: &&Resident| p.in_sight() && p.talk.is_some_and(|t| t.topic().is_some());
    // Cinema Tango listens to whoever it is there to film, and anybody standing nearer waits.
    let filmed = play.cinema.as_ref().filter(|_| play.cam == crate::CamMode::Cinema).and_then(|c| match c.subject {
        Subject::Person(i) => game.people.get(i),
        _ => None,
    });
    let nearest = |p: &Resident| {
        let Some(q) = p.talk.and_then(|t| game.people.get(t.with)) else { return f32::MAX };
        if filmed.is_some_and(|f| std::ptr::eq(f, p) || std::ptr::eq(f, q)) { 0.0 } else { p.pos.distance(ear).min(q.pos.distance(ear)) }
    };
    let ear = game.people.iter().filter(talking).map(nearest).fold(f32::MAX, f32::min);
    let mut all: Vec<Said> = game
        .people
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            // A story told to a whole room, or a word between two.
            let tale = game.voice(i).map(|(_, tale)| tale);
            let talk = p.talk.filter(|t| t.speaking() && t.topic().is_some());
            // Or something said to the rover itself.
            let aside = game.aside(i);
            let (t, lasts) = aside.as_ref().map(|a| (a.t, a.lasts)).or(tale.map(|t| (t.into_line(), Tale::LINE))).or(talk.map(|t| (t.into_turn(), 3.2)))?;
            let head = p.face_at();
            let away = head.distance(eye);
            if away > RANGE || !p.in_sight() {
                return None;
            }
            let size = 0.1 * p.build.height;
            let face = look(head)?.distance(look(head + up * size)?);
            if face < FAINT || !sees(p, head) {
                return None;
            }
            let heard = if aside.is_some() { hears(p, face, EARSHOT) } else if tale.is_some() { hears(p, face, CARRIES) } else { hears(p, face, EARSHOT) && nearest(p) <= ear + 0.01 };
            let words = if heard { game.words(i) } else { None };
            let pictures = game.pictures(i);
            if pictures.is_empty() && words.is_none() {
                return None;
            }
            let shown = ((t - 0.1) / 0.18).min((lasts - 0.1 - t) / 0.2).clamp(0.0, 1.0);
            let noted = driving && (tale.is_some_and(|t| t.noted) || talk.is_some_and(|t| t.noted() && t.beat() == 2) || aside.as_ref().is_some_and(|a| a.noted));
            let hint = aside.filter(|a| a.asks && driving).map(|_| play.pad.say("yes <W> <S> <W>    no <A> <D> <A>", "yes {RT} {LT} {RT}    no LS left right left"));
            // Sat down they are back over the bench, and taller in the back than a bent knee allows.
            let crown = head + Vec3::Y * (0.17 + 0.1 * p.seat) * p.build.height - p.forward() * (PERCH * p.seat);
            Some(Said { away, noted, hint,tip: look(crown)?, pictures, words, shown })
        })
        .collect();
    // What there are words for goes down first, and the rest fit round it.
    all.sort_by(|a, b| b.words.is_some().cmp(&a.words.is_some()).then(a.away.total_cmp(&b.away)));
    all.truncate(VOICES);
    let screen = ctx.content_rect().shrink(14.0);
    let mut taken: Vec<Rect> = Vec::new();
    for said in &all {
        if said.shown > 0.0 && screen.contains(said.tip) {
            taken.extend(card(ctx, said, screen, &taken));
        }
    }
}

fn card(ctx: &egui::Context, said: &Said, screen: Rect, taken: &[Rect]) -> Option<Rect> {
    let ink = INK.gamma_multiply(said.shown);
    let paint = ctx.layer_painter(egui::LayerId::background());
    let close = said.words.is_some();
    // Whole points to a dot, or the pictures shimmer.
    let dot = if said.away < 14.0 || close { 2.0 } else { 1.5 };
    let one = V2::new(WIDE as f32, TALL as f32) * dot;
    let gap = 5.0 * dot;
    let n = said.pictures.len() as f32;
    let row = if n > 0.0 { V2::new(n * one.x + (n - 1.0) * gap, one.y) } else { V2::ZERO };
    let words = said.words.as_ref().map(|w| ctx.fonts_mut(|f| f.layout(w.clone(), mono(14.0), ink, 250.0)));
    let text = words.as_ref().map_or(V2::ZERO, |g| g.size());
    let note = said.noted.then(|| ctx.fonts_mut(|f| f.layout_no_wrap("on your map".into(), mono(11.0), PENCIL.gamma_multiply(said.shown))));
    let mut text = text;
    if let Some(note) = &note {
        text = V2::new(text.x.max(note.size().x + 14.0), text.y + note.size().y + 5.0);
    }
    let hint = said.hint.as_ref().map(|h| ctx.fonts_mut(|f| f.layout_no_wrap(h.clone(), mono(11.0), PENCIL.gamma_multiply(said.shown))));
    if let Some(hint) = &hint {
        text = V2::new(text.x.max(hint.size().x), text.y + hint.size().y + 6.0);
    }
    let between = if n > 0.0 && close { 6.0 } else { 0.0 };
    let pad = V2::new(10.0, 8.0);
    let size = V2::new(row.x.max(text.x), row.y + between + text.y) + pad * 2.0;
    let tail = 9.0;
    let mut rect = Rect::from_min_size(said.tip - V2::new(size.x * 0.5, size.y + tail), size);
    rect = rect.translate(V2::new((screen.min.x - rect.min.x).max(0.0) - (rect.max.x - screen.max.x).max(0.0), 0.0));
    // Two talking at once stack up, the nearer one lowest.
    for _ in 0..taken.len() {
        if let Some(under) = taken.iter().find(|t| t.expand(4.0).intersects(rect)) {
            rect = rect.translate(V2::new(0.0, under.min.y - 6.0 - rect.max.y));
        }
    }
    rect = rect.translate(V2::new(0.0, (screen.min.y - rect.min.y).max(0.0)));
    // No room for it is better than one on top of another.
    if taken.iter().any(|t| t.intersects(rect)) {
        return None;
    }
    let paper = CARD.gamma_multiply(said.shown);
    let foot = said.tip.x.clamp(rect.min.x + 14.0, rect.max.x - 14.0);
    let shade = Color32::from_black_alpha((70.0 * said.shown) as u8);
    paint.rect_filled(rect.translate(V2::new(1.5, 2.5)), 4.0, shade);
    paint.rect_filled(rect, 4.0, paper);
    if said.tip.y > rect.max.y {
        let point = Pos2::new(foot + (said.tip.x - foot).clamp(-10.0, 10.0), (rect.max.y + tail).min(said.tip.y));
        paint.add(egui::Shape::convex_polygon(vec![Pos2::new(foot - 6.0, rect.max.y - 0.5), Pos2::new(foot + 6.0, rect.max.y - 0.5), point], paper, Stroke::NONE));
    }
    let mut at = Pos2::new(rect.center().x - row.x * 0.5, rect.min.y + pad.y).round();
    for icon in &said.pictures {
        stencil(&paint, *icon, at, dot, ink);
        at.x += one.x + gap;
    }
    if let Some(words) = words {
        paint.galley(Pos2::new(rect.center().x - words.size().x * 0.5, rect.min.y + pad.y + row.y + between), words, ink);
    }
    if let Some(note) = note {
        let at = Pos2::new(rect.center().x - note.size().x * 0.5 + 7.0, rect.max.y - pad.y - note.size().y);
        let ring = Stroke::new(1.5_f32, PENCIL.gamma_multiply(said.shown));
        paint.circle_stroke(Pos2::new(at.x - 9.0, at.y + note.size().y * 0.5), 4.0, ring);
        paint.galley(at, note, PENCIL);
    }
    if let Some(hint) = hint {
        paint.galley(Pos2::new(rect.center().x - hint.size().x * 0.5, rect.max.y - pad.y - hint.size().y), hint, PENCIL);
    }
    Some(rect)
}

fn stencil(paint: &egui::Painter, icon: Icon, at: Pos2, dot: f32, ink: Color32) {
    for (y, row) in picture(icon).iter().enumerate() {
        let mut from = 0;
        // A run of dots is one bar.
        for part in row.split('.') {
            if !part.is_empty() {
                let corner = at + V2::new(from as f32, y as f32) * dot;
                paint.rect_filled(Rect::from_min_size(corner, V2::new(part.len() as f32 * dot, dot)), 0.0, ink);
            }
            from += part.len() + 1;
        }
    }
}
