//! The one way talk is shown. What two people say rises between them, just
//! above head level: the newest line nearest their heads with a tail to
//! whoever said it, the lines before it stacked above and fading. A line
//! is drawn over the head of whoever said it, so two who talk across a
//! room each keep their own words and nobody standing between them is
//! taken for the speaker; a close pair's lines lean left and right of one
//! another. The film camera, a followed
//! pair, people talking in passing and a whispered scene all draw this.
use super::*;

/// One spoken line and the name to put before it.
pub(super) struct Voice<'a> {
    pub who: usize,
    pub name: &'a str,
    pub text: &'a str,
}

#[derive(Clone, Copy)]
pub(super) struct Look {
    size: f32,
    wrap: f32,
    /// Earlier lines kept above the newest.
    older: usize,
}

/// A close shot by the film camera.
pub(super) const FILM: Look = Look { size: 18., wrap: 400., older: 3 };
/// The pair the player is standing with.
pub(super) const NEAR: Look = Look { size: 14., wrap: 300., older: 3 };
/// People talking somewhere in the street.
pub(super) const PASSING: Look = Look { size: 13., wrap: 230., older: 1 };

/// How strongly a line shows by its distance from the newest.
const FADE: [f32; 5] = [1., 0.8, 0.58, 0.38, 0.];
/// Seconds a new line takes to settle in.
const SETTLE: f64 = 0.3;
const GAP: f32 = 4.;
/// Clear air between the heads and the newest line.
const LIFT: f32 = 16.;
/// How far short of the speaker's head the tail of the newest line stops,
/// and the longest it is drawn.
const TAIL_SHORT: f32 = 5.;
const TAIL_LONG: f32 = 150.;

#[derive(Clone, Copy, Default)]
struct Motion {
    count: usize,
    since: f64,
    seen: f64,
    at: Pos2,
}

struct Pill {
    side: f32,
    /// Where its speaker's head is, left or right of the pair's middle.
    aside: Option<f32>,
    size: egui::Vec2,
    opacity: f32,
    who: usize,
    name: usize,
    text: usize,
}

fn fade(rank: usize) -> f32 {
    FADE[rank.min(FADE.len() - 1)]
}

/// Draw the exchange `said` so far. `heads` holds whichever of the speakers
/// can be seen; with none in the picture the lines rest in the lower third.
/// Returns what was covered, or nothing when the newest line would lie over
/// something already `placed`.
#[allow(clippy::too_many_arguments)]
pub(super) fn stack(
    ctx: &egui::Context,
    painter: &egui::Painter,
    key: impl std::hash::Hash,
    said: &[Voice],
    heads: &[(usize, Pos2)],
    look: Look,
    strength: f32,
    placed: Option<&mut Vec<egui::Rect>>,
) -> Option<egui::Rect> {
    said.last()?;
    let bounds = painter.clip_rect().shrink(8.);
    if bounds.width() < 60. || bounds.height() < 40. {
        return None;
    }
    let heads: Vec<_> = heads.iter().copied().filter(|(_, at)| bounds.expand(40.).contains(*at)).collect();
    let head = |who: usize| heads.iter().find(|(id, _)| *id == who).map(|(_, at)| *at);
    let target = if heads.is_empty() {
        pos2(bounds.center().x, bounds.top() + bounds.height() * 0.86)
    } else {
        let x = heads.iter().map(|(_, at)| at.x).sum::<f32>() / heads.len() as f32;
        let y = heads.iter().map(|(_, at)| at.y).fold(f32::INFINITY, f32::min);
        pos2(x, y - LIFT)
    };
    // Follow the heads without shaking with every step they take.
    let now = ctx.input(|input| input.time);
    let id = egui::Id::new(("voices", egui::Id::new(key)));
    let mut motion = ctx.data(|data| data.get_temp::<Motion>(id)).unwrap_or_default();
    let fresh = now - motion.seen > 0.4 || now < motion.seen;
    if fresh || motion.at.distance(target) > 140. {
        motion.at = target;
    } else {
        let ease = 1. - (-(now - motion.seen) as f32 * 14.).exp();
        motion.at += (target - motion.at) * ease;
    }
    if motion.count != said.len() {
        // Lines already up when the player arrives are simply there.
        motion.since = if fresh && said.len() > 1 { now - SETTLE } else { now };
        motion.count = said.len();
    }
    motion.seen = now;
    ctx.data_mut(|data| data.insert_temp(id, motion));
    let settled = (((now - motion.since) / SETTLE).clamp(0., 1.)) as f32;
    let settled = settled * settled * (3. - 2. * settled);
    let at = motion.at;

    // Which side of the pair each speaker stands on.
    let opener = said[0].who;
    let side = |who: usize| {
        let mine = head(who)?;
        let other = heads.iter().find(|(id, _)| *id != who)?.1;
        Some(if mine.x < other.x { -1. } else { 1. })
    };
    // How far to one side of the pair's middle each speaker stands. A line
    // is drawn over the one who said it, so that when the two are well
    // apart (or somebody else is standing between them) it is not read as
    // belonging to whoever happens to be underneath.
    let aside = |who: usize| head(who).filter(|_| heads.len() > 1).map(|mine| mine.x - target.x);
    let font = FontId::proportional(look.size);
    let wrap = look.wrap.min(bounds.width() - 44.);
    let mut names = Vec::new();
    let mut texts = Vec::new();
    let mut pills = Vec::new();
    for (rank, voice) in said.iter().rev().take(look.older + 1).enumerate() {
        let before = if rank == 0 { 0. } else { fade(rank - 1) };
        let opacity = (before + (fade(rank) - before) * settled) * strength;
        let tint = if voice.who == opener { MINT } else { GOLD };
        let name = painter.layout_no_wrap(voice.name.to_owned(), font.clone(), tint.gamma_multiply(opacity));
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = wrap;
        job.append(voice.text, name.size().x + look.size * 0.45, egui::TextFormat {
            font_id: font.clone(),
            color: theme::BRIGHT.gamma_multiply(opacity),
            ..Default::default()
        });
        let words = painter.layout_job(job);
        pills.push(Pill {
            side: side(voice.who).unwrap_or(0.),
            aside: aside(voice.who),
            size: egui::vec2(words.size().x.max(name.size().x), words.size().y.max(name.size().y))
                + egui::vec2(look.size * 1.3, look.size * 0.7),
            opacity,
            who: voice.who,
            name: names.len(),
            text: texts.len(),
        });
        names.push(name);
        texts.push(words);
    }
    // Earlier lines give way before the newest is pushed off the heads.
    let height = |pills: &[Pill]| pills.iter().map(|p| p.size.y + GAP).sum::<f32>() - GAP;
    while pills.len() > 1 && at.y - height(&pills) < bounds.top() {
        pills.pop();
    }
    let both = pills.iter().any(|p| p.side < 0.) && pills.iter().any(|p| p.side > 0.);
    let widest = pills.iter().map(|p| p.size.x).fold(0., f32::max);
    let column = (widest + if both { look.size * 1.6 } else { 0. }).min(bounds.width());
    let left = (at.x - column / 2.).min(bounds.right() - column).max(bounds.left());
    let mut bottom = at.y.min(bounds.bottom()).max(bounds.top() + pills[0].size.y);
    let rise = (1. - settled) * (pills[0].size.y + GAP);
    let mut rects = Vec::new();
    for (rank, pill) in pills.iter().enumerate() {
        let leaning = left + (column - pill.size.x) * (pill.side + 1.) / 2.;
        let x = match pill.aside {
            // Never nearer the middle than the old lean, so a close pair's
            // lines still step left and right of one another.
            Some(aside) => {
                let over = at.x + aside - pill.size.x / 2.;
                let x = if pill.side < 0. { over.min(leaning) } else { over.max(leaning) };
                x.min(bounds.right() - pill.size.x).max(bounds.left())
            }
            None => leaning,
        };
        let y = bottom - pill.size.y + if rank == 0 { 0. } else { rise };
        rects.push(egui::Rect::from_min_size(pos2(x, y), pill.size));
        bottom -= pill.size.y + GAP;
    }
    if let Some(placed) = placed {
        if placed.iter().any(|other| other.expand(3.).intersects(rects[0])) {
            return None;
        }
        placed.extend(rects.iter().copied());
    }
    let mut covered = rects[0];
    for (rank, (pill, rect)) in pills.iter().zip(&rects).enumerate().rev() {
        // The backing fades less than the words, so an old line stays legible.
        let [r, g, b, _] = theme::NIGHT.to_array();
        let paper = C::from_rgba_unmultiplied(r, g, b, (232. * pill.opacity.powf(0.5)) as u8);
        painter.rect_filled(*rect, look.size * 0.6, paper);
        if rank == 0
            && let Some(tip) = head(pill.who)
            && tip.y > rect.bottom() + 5.
        {
            let x = tip.x.clamp(rect.left() + 12., rect.right() - 12.);
            let base = rect.bottom() - 1.;
            // The tail reaches most of the way to the one speaking: a
            // stub when they are right underneath, a long thin point when
            // the other's head set the height or they stand off to a side.
            let reach = pos2(tip.x, tip.y - TAIL_SHORT) - pos2(x, base);
            let end = pos2(x, base) + reach.normalized() * reach.length().clamp(8., TAIL_LONG);
            painter.add(egui::Shape::convex_polygon(
                vec![pos2(x - 6., base), pos2(x + 6., base), end],
                paper,
                egui::Stroke::NONE,
            ));
        }
        let ink = rect.min + egui::vec2(look.size * 0.65, look.size * 0.35);
        painter.galley(ink, texts[pill.text].clone(), theme::BRIGHT);
        painter.galley(ink, names[pill.name].clone(), theme::BRIGHT);
        covered = covered.union(*rect);
    }
    Some(covered)
}

/// The exchange of `event` up to and including line `at`, by first names.
pub(super) fn of_event<'a>(d: &'a sim_core::Content, said: &'a [sim_core::Line]) -> Vec<Voice<'a>> {
    said.iter()
        .map(|line| Voice { who: line.who, name: first_name(d, line.who), text: &line.text })
        .collect()
}

pub(super) fn first_name(d: &sim_core::Content, who: usize) -> &str {
    d.people.get(who).map_or("Someone", |p| p.name.split(' ').next().unwrap_or(&p.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(output: &egui::FullOutput) -> Vec<(String, egui::Rect, u8)> {
        output.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => {
                let alpha = t.galley.job.sections.first().map_or(255, |s| s.format.color.a());
                Some((t.galley.text().to_owned(), t.visual_bounding_rect(), alpha))
            }
            _ => None,
        }).collect()
    }

    fn run(ctx: &egui::Context, time: f64, lines: &[(usize, &str)], heads: &[(usize, Pos2)]) -> egui::FullOutput {
        let screen = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(900., 600.));
        ctx.run(egui::RawInput { screen_rect: Some(screen), time: Some(time), ..Default::default() }, |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            let said: Vec<_> = lines.iter()
                .map(|&(who, text)| Voice { who, name: if who == 1 { "Ari" } else { "Bea" }, text })
                .collect();
            stack(ctx, &painter, 7_u64, &said, heads, NEAR, 1., None).unwrap();
        })
    }

    #[test]
    fn lines_rise_between_the_speakers_and_fade_with_age() {
        let ctx = egui::Context::default();
        let heads = [(1, pos2(400., 400.)), (2, pos2(520., 396.))];
        let lines = [(1, "Coming down to the boats?"), (2, "After supper."), (1, "I will wait."), (2, "Do."),
            (1, "Bring the lamp."), (2, "Always.")];
        let mut time = 0.;
        for n in 1..=lines.len() {
            run(&ctx, time, &lines[..n], &heads);
            time += 1.;
        }
        let drawn = texts(&run(&ctx, time, &lines, &heads));
        let find = |text: &str| drawn.iter().find(|(t, ..)| t == text).cloned();
        // The oldest lines have gone; the rest climb in order above the heads.
        assert!(find(lines[0].1).is_none() && find(lines[1].1).is_none());
        let rows: Vec<_> = lines[2..].iter().map(|(_, text)| find(text).unwrap()).collect();
        for pair in rows.windows(2) {
            assert!(pair[0].1.bottom() < pair[1].1.top(), "older lines sit above newer ones");
            assert!(pair[0].2 < pair[1].2, "and are fainter");
        }
        let newest = rows.last().unwrap();
        assert_eq!(newest.2, 255);
        assert!(newest.1.bottom() < 396. - 8., "clear of both heads");
        // Each leans to its speaker's side: Ari stands on the left.
        assert!(rows[2].1.left() < newest.1.left());
        assert!(newest.1.right() > 460.);
    }

    /// Two who talk across a room, with other people standing between
    /// them: nobody in the middle is mistaken for the one speaking.
    #[test]
    fn a_line_is_drawn_over_whoever_said_it_when_the_two_stand_apart() {
        let ctx = egui::Context::default();
        let heads = [(1, pos2(150., 400.)), (2, pos2(760., 330.))];
        let lines = [(1, "Coming down to the boats?"), (2, "After supper.")];
        run(&ctx, 0., &lines[..1], &heads);
        let output = run(&ctx, 2., &lines, &heads);
        let drawn = texts(&output);
        let find = |text: &str| drawn.iter().find(|(t, ..)| t == text).unwrap().1;
        let (asked, answered) = (find(lines[0].1), find(lines[1].1));
        assert!((asked.center().x - 150.).abs() < 40., "{asked:?}");
        assert!((answered.center().x - 760.).abs() < 40., "{answered:?}");
        // Neither lies over either head, and the older is still the higher.
        assert!(asked.bottom() < answered.top() && answered.bottom() < 330. - 8.);
        // The newest has a tail that comes down to the one who said it.
        let tail = output.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Path(path) if path.points.len() == 3 => Some(path.points[2]),
            _ => None,
        }).unwrap();
        assert!((tail.x - 760.).abs() < 8. && (318. ..330.).contains(&tail.y), "{tail:?}");
    }

    #[test]
    fn a_pair_at_the_top_edge_or_out_of_shot_still_has_its_words() {
        let ctx = egui::Context::default();
        let lines = [(1, "Coming down to the boats?"), (2, "After supper."), (1, "I will wait.")];
        let screen = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(900., 600.));
        // Under the top edge only the newest line is kept, inside the picture.
        let drawn = texts(&run(&ctx, 0., &lines, &[(1, pos2(880., 44.)), (2, pos2(820., 40.))]));
        assert!(drawn.iter().any(|(t, ..)| t == lines[2].1));
        assert!(!drawn.iter().any(|(t, ..)| t == lines[0].1));
        assert!(drawn.iter().all(|(_, rect, _)| screen.contains_rect(*rect)));
        // Nobody in the picture: the lower third.
        let ctx = egui::Context::default();
        let drawn = texts(&run(&ctx, 0., &lines, &[]));
        let newest = drawn.iter().find(|(t, ..)| t == lines[2].1).unwrap();
        assert!(newest.1.top() > 400. && screen.contains_rect(newest.1));
        assert!(drawn.iter().any(|(t, ..)| t == lines[0].1));
    }

    #[test]
    fn a_new_line_settles_in_without_a_jump() {
        let ctx = egui::Context::default();
        let heads = [(1, pos2(400., 400.)), (2, pos2(520., 396.))];
        let lines = [(1, "Coming down to the boats?"), (2, "After supper.")];
        run(&ctx, 0., &lines[..1], &heads);
        let before = texts(&run(&ctx, 2., &lines[..1], &heads));
        let first = |drawn: &[(String, egui::Rect, u8)]| drawn.iter().find(|(t, ..)| t == lines[0].1).unwrap().1;
        // The instant the answer starts, the first line is where it was.
        let start = texts(&run(&ctx, 2.01, &lines, &heads));
        assert!((first(&start).top() - first(&before).top()).abs() < 3.);
        let answer = start.iter().find(|(t, ..)| t == lines[1].1).unwrap();
        assert!(answer.2 < 40);
        // Nor does the line already up lose its backing while the next arrives.
        let output = run(&ctx, 2.02, &lines, &heads);
        let backing = output.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Rect(rect) => Some(rect.fill.a()),
            _ => None,
        }).max().unwrap();
        assert!(backing > 200, "{backing}");
        let after = texts(&run(&ctx, 3., &lines, &heads));
        assert!(first(&after).bottom() < first(&before).top() + 4.);
    }
}
